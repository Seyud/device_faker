// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (c) 2025-2026 Seyud
// Device Faker: https://github.com/Seyud/device_faker

use std::ffi::CStr;

use anyhow::Context;
use jni::{EnvUnowned, sys as jni_sys};
use log::debug;

use crate::config::{MergedAppConfig, NumberSetting, field_str};
use crate::jni_raw::RawEnv;

/// 根据合并配置伪装 android.os.Build 的静态字段。
///
/// 全程走裸 JNI（见 [`crate::jni_raw`]）：不创建 `jni` crate 的 `AttachGuard`，不访问
/// `thread_local!`，避免模块 `DlCloseModuleLibrary` 卸载后留下悬空的 pthread_key 析构。
pub fn fake_build_fields(
    env: &mut EnvUnowned,
    merged_config: &MergedAppConfig,
) -> anyhow::Result<()> {
    let jenv = RawEnv::new(env);
    let build_class = jenv
        .find_class(c"android/os/Build")
        .context("Failed to find android.os.Build class")?;

    let result = (|| -> anyhow::Result<()> {
        // 字段取值走 `config::field_str`：与属性表生成同一份归一化
        // （未设置 / 空串 / `__DELETE__` 跳过，`__EMPTY__` 归一化为空串），
        // 保证 `Build.*` 与对应系统属性看到同一个值。
        set_string_fields(
            &jenv,
            build_class,
            &[
                (c"MANUFACTURER", field_str(&merged_config.manufacturer)),
                (c"BRAND", field_str(&merged_config.brand)),
                (c"MODEL", field_str(&merged_config.model)),
                (c"DEVICE", field_str(&merged_config.device)),
                (c"PRODUCT", field_str(&merged_config.product)),
                (c"HARDWARE", field_str(&merged_config.hardware)),
                (c"BOARD", field_str(&merged_config.board)),
                // API 29+ 存在；Build.SOC_MODEL 的属性来源是 ro.soc.model
                (c"SOC_MODEL", field_str(&merged_config.soc_model)),
                (c"FINGERPRINT", field_str(&merged_config.fingerprint)),
                (c"ID", field_str(&merged_config.build_id)),
                // Build.DISPLAY 的属性来源是 ro.build.display.id（单一属性，无分区副本）
                (c"DISPLAY", field_str(&merged_config.display_id)),
            ],
        )?;

        fake_attestation_fields(&jenv, build_class, merged_config)?;
        fake_version_fields(&jenv, merged_config)?;

        Ok(())
    })();

    // 无论成败都回收局部引用（Build 类只在这里用一次）。
    jenv.delete_local_ref(build_class);
    result
}

/// 写入一组静态字符串字段；未配置（`None`）的字段跳过。
fn set_string_fields(
    env: &RawEnv,
    class: jni_sys::jclass,
    fields: &[(&CStr, Option<&str>)],
) -> anyhow::Result<()> {
    for (name, value) in fields {
        if let Some(value) = value {
            set_build_field(env, class, name, value)?;
        }
    }
    Ok(())
}

/// 伪装 Android 15+ 的 attestation 身份字段（`Build.*_FOR_ATTESTATION`）。
///
/// 这组字段由 zygote 预初始化 `android.os.Build` 时按 `ro.product.*_for_attestation`
/// （缺失时回落 `ro.product.vendor.*`）算好、fork 后继承；而该属性落在
/// `build_attestation_prop` 上下文——app 域连 area 都不映射，属性侧 COW 改不动 app 看到的
/// 字段值，因此只能在 Java 层改写。字段在本 ROM 上不存在（Android < 15 或 ROM 未导出）
/// 时静默跳过。
///
/// 值与公开身份字段同源：`MANUFACTURER` ← manufacturer、`BRAND` ← brand、
/// `DEVICE` ← device、`MODEL` ← model、`PRODUCT` ← product（回落 name）。
fn fake_attestation_fields(
    env: &RawEnv,
    build_class: jni_sys::jclass,
    merged_config: &MergedAppConfig,
) -> anyhow::Result<()> {
    set_attestation_field(
        env,
        build_class,
        &[
            (
                c"MANUFACTURER_FOR_ATTESTATION",
                field_str(&merged_config.manufacturer),
            ),
            (c"BRAND_FOR_ATTESTATION", field_str(&merged_config.brand)),
            (c"DEVICE_FOR_ATTESTATION", field_str(&merged_config.device)),
            (c"MODEL_FOR_ATTESTATION", field_str(&merged_config.model)),
            (
                c"PRODUCT_FOR_ATTESTATION",
                field_str(&merged_config.product).or_else(|| field_str(&merged_config.name)),
            ),
        ],
    )
}

/// 写入「本 ROM 可能不存在」的 attestation 字段：未配置值或字段缺失时只记 debug 日志并跳过。
///
/// `get_static_field_id` 在字段缺失时会清掉挂起的 `NoSuchFieldError`，
/// 因此探测失败不会给后续 JNI 调用留下挂起异常。
fn set_attestation_field(
    env: &RawEnv,
    build_class: jni_sys::jclass,
    fields: &[(&CStr, Option<&str>)],
) -> anyhow::Result<()> {
    for (field_name, value) in fields {
        let Some(value) = value else {
            continue;
        };

        if env
            .get_static_field_id(build_class, field_name, c"Ljava/lang/String;")
            .is_none()
        {
            debug!(
                "Build.{} absent on this ROM, attestation fake skipped",
                field_name.to_string_lossy()
            );
            continue;
        }

        set_build_field(env, build_class, field_name, value)?;
    }

    Ok(())
}

fn fake_version_fields(env: &RawEnv, merged_config: &MergedAppConfig) -> anyhow::Result<()> {
    let version_class = env
        .find_class(c"android/os/Build$VERSION")
        .context("Failed to find Build.VERSION class")?;

    let result = (|| -> anyhow::Result<()> {
        set_string_fields(
            env,
            version_class,
            &[(c"RELEASE", field_str(&merged_config.android_version))],
        )?;

        // `__DELETE__`（NumberSetting::Delete）不伪装该字段：与字符串字段的
        // `__DELETE__` 语义一致——只由 delete_props 列表在 companion 侧删除属性，
        // Java 层字段保持系统原值。
        if let Some(sdk_int) = merged_config.sdk_int.and_then(NumberSetting::value) {
            set_build_int_field(env, version_class, c"SDK_INT", sdk_int as i32)?;
        }

        set_string_fields(
            env,
            version_class,
            &[
                // Build.VERSION.INCREMENTAL 的属性来源是 ro.build.version.incremental
                (c"INCREMENTAL", field_str(&merged_config.incremental)),
                // Build.VERSION.SECURITY_PATCH 的属性来源是 ro.build.version.security_patch
                (c"SECURITY_PATCH", field_str(&merged_config.security_patch)),
            ],
        )?;

        Ok(())
    })();

    env.delete_local_ref(version_class);
    result
}

fn set_build_field(
    env: &RawEnv,
    build_class: jni_sys::jclass,
    field_name: &CStr,
    value: &str,
) -> anyhow::Result<()> {
    let field_id = env
        .get_static_field_id(build_class, field_name, c"Ljava/lang/String;")
        .with_context(|| {
            format!(
                "Failed to get field ID for Build.{}",
                field_name.to_string_lossy()
            )
        })?;

    let new_value = env
        .new_string(value)
        .with_context(|| format!("Failed to create string for {value}"))?;

    env.set_static_object_field(build_class, field_id, new_value);
    // 局部引用用完即释，避免字段多时堆积。
    env.delete_local_ref(new_value);

    Ok(())
}

fn set_build_int_field(
    env: &RawEnv,
    build_class: jni_sys::jclass,
    field_name: &CStr,
    value: i32,
) -> anyhow::Result<()> {
    let field_id = env
        .get_static_field_id(build_class, field_name, c"I")
        .with_context(|| {
            format!(
                "Failed to get field ID for Build.{}",
                field_name.to_string_lossy()
            )
        })?;

    env.set_static_int_field(build_class, field_id, value);

    Ok(())
}
