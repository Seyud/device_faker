// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (c) 2025-2026 Seyud
// Device Faker: https://github.com/Seyud/device_faker

//! 裸 JNI 调用（不经过 `jni` crate 的 `EnvUnowned::with_env` / `JString` 转换）。
//!
//! Android 上 Rust std 的 `thread_local!` 走 `pthread_key_create`（`target_thread_local`
//! 为 false），析构函数 `destroy_value::<T>` 位于本模块的代码段。`jni` crate 的
//! `with_env` 会创建 `AttachGuard` 并访问其 `TLS_ATTACH_GUARD`，`JString` 的
//! `to_string()` 也经 `JavaVM::singleton()` 走 attach——两者都会注册 pthread_key，
//! 而模块随后被 `DlCloseModuleLibrary` 卸载，进程的 pthread_key 表里就留下指向已卸载
//! 代码的悬空析构。
//!
//! 这里只借用 zygisk 回调传入的 `JNIEnv*`（`EnvUnowned::as_raw()`）直接调用 JNI 函数表，
//! 不 attach 线程、不访问任何 `thread_local!`。

use std::ffi::CStr;
use std::ptr;

use jni::refs::Reference as _;
use jni::sys as jni_sys;
use jni::{EnvUnowned, objects::JString};

/// 借来的 JNIEnv 句柄：不拥有线程附着状态，也不触发任何 TLS 注册。
pub(crate) struct RawEnv {
    env: *mut jni_sys::JNIEnv,
}

impl RawEnv {
    /// 取 `EnvUnowned` 的裸 JNIEnv 指针（`as_raw()` 不建立 `AttachGuard`，无副作用）。
    pub(crate) fn new(env: &EnvUnowned<'_>) -> Self {
        Self { env: env.as_raw() }
    }

    fn interface(&self) -> &jni_sys::JNINativeInterface_ {
        // SAFETY: `env` 由 zygisk 的 pre_app_specialize 回调传入，调用期间有效；
        // `*env` 指向 JVM 的函数表（进程级静态表）。
        unsafe { &**self.env }
    }

    /// 把 Java `String` 读成 Rust `String`（`GetStringUTFChars`）。
    pub(crate) fn get_string(&self, string: &JString<'_>) -> Option<String> {
        let raw = string.as_raw() as jni_sys::jstring;
        if raw.is_null() {
            return None;
        }
        let interface = self.interface();
        // SAFETY: raw 是当前 JNI 栈帧内的合法 jstring；get/release 必须成对。
        unsafe {
            let chars = (interface.v1_2.GetStringUTFChars)(self.env, raw, ptr::null_mut());
            if chars.is_null() {
                return None;
            }
            let value = CStr::from_ptr(chars).to_string_lossy().into_owned();
            (interface.v1_2.ReleaseStringUTFChars)(self.env, raw, chars);
            Some(value)
        }
    }

    /// `FindClass`；失败（返回 NULL）时清掉挂起的异常并返回 `None`。
    pub(crate) fn find_class(&self, name: &CStr) -> Option<jni_sys::jclass> {
        let interface = self.interface();
        // SAFETY: `name` 以 NUL 结尾；FindClass 返回局部引用。
        unsafe {
            let class = (interface.v1_2.FindClass)(self.env, name.as_ptr());
            if class.is_null() {
                self.clear_exception();
                return None;
            }
            Some(class)
        }
    }

    /// `GetStaticFieldID`；字段不存在时清掉 `NoSuchFieldError` 并返回 `None`
    /// （与原 `jni::Env::get_static_field_id` 的行为一致：不留下挂起异常）。
    pub(crate) fn get_static_field_id(
        &self,
        class: jni_sys::jclass,
        name: &CStr,
        signature: &CStr,
    ) -> Option<jni_sys::jfieldID> {
        let interface = self.interface();
        // SAFETY: name / signature 都以 NUL 结尾。
        unsafe {
            let field = (interface.v1_2.GetStaticFieldID)(
                self.env,
                class,
                name.as_ptr(),
                signature.as_ptr(),
            );
            if field.is_null() {
                self.clear_exception();
                return None;
            }
            Some(field)
        }
    }

    /// 用 UTF-16 新建 Java `String`（`NewString`）：对任意 Rust 字符串（含非 BMP 字符）
    /// 都正确，不依赖 modified UTF-8 编码细节。
    pub(crate) fn new_string(&self, value: &str) -> Option<jni_sys::jstring> {
        let utf16: Vec<u16> = value.encode_utf16().collect();
        let interface = self.interface();
        // SAFETY: utf16.as_ptr() 指向 len 个 jchar；NewString 会复制内容。
        unsafe {
            let string = (interface.v1_2.NewString)(
                self.env,
                utf16.as_ptr() as *const jni_sys::jchar,
                utf16.len() as jni_sys::jsize,
            );
            if string.is_null() {
                self.clear_exception();
                return None;
            }
            Some(string)
        }
    }

    pub(crate) fn set_static_object_field(
        &self,
        class: jni_sys::jclass,
        field: jni_sys::jfieldID,
        value: jni_sys::jstring,
    ) {
        let interface = self.interface();
        // SAFETY: class / field 来自本轮成功调用；value 是 String 引用。
        unsafe {
            (interface.v1_2.SetStaticObjectField)(self.env, class, field, value);
        }
    }

    pub(crate) fn set_static_int_field(
        &self,
        class: jni_sys::jclass,
        field: jni_sys::jfieldID,
        value: jni_sys::jint,
    ) {
        let interface = self.interface();
        // SAFETY: class / field 来自本轮成功调用。
        unsafe {
            (interface.v1_2.SetStaticIntField)(self.env, class, field, value);
        }
    }

    /// 释放局部引用。
    pub(crate) fn delete_local_ref(&self, object: jni_sys::jobject) {
        if object.is_null() {
            return;
        }
        let interface = self.interface();
        // SAFETY: object 是本栈帧内创建/返回的局部引用。
        unsafe {
            (interface.v1_2.DeleteLocalRef)(self.env, object);
        }
    }

    /// 清掉挂起异常（例如探测可选字段时的 `NoSuchFieldError`）。
    fn clear_exception(&self) {
        let interface = self.interface();
        // SAFETY: 同一 JNIEnv，在 JNI 调用线程上使用。
        unsafe {
            if (interface.v1_2.ExceptionCheck)(self.env) {
                (interface.v1_2.ExceptionClear)(self.env);
            }
        }
    }
}
