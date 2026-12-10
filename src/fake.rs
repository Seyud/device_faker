// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (c) 2025-2026 Seyud
// Device Faker: https://github.com/Seyud/device_faker

use anyhow::Context;
use jni::{
    Env, EnvUnowned, jni_sig, jni_str,
    objects::{JClass, JValue},
    strings::JNIStr,
};
use log::debug;

use crate::config::{MergedAppConfig, NumberSetting, field_str};

/// 根据合并配置伪装 android.os.Build 的静态字段。
pub fn fake_build_fields(
    env: &mut EnvUnowned,
    merged_config: &MergedAppConfig,
) -> anyhow::Result<()> {
    env.with_env(|jenv| -> Result<(), jni::errors::Error> {
        let build_class = jenv.find_class(jni_str!("android/os/Build"))?;

        // 字段取值走 `config::field_str`：与属性表生成同一份归一化
        // （未设置 / 空串 / `__DELETE__` 跳过，`__EMPTY__` 归一化为空串），
        // 保证 `Build.*` 与对应系统属性看到同一个值。
        set_string_fields(
            jenv,
            &build_class,
            &[
                (
                    jni_str!("MANUFACTURER"),
                    field_str(&merged_config.manufacturer),
                ),
                (jni_str!("BRAND"), field_str(&merged_config.brand)),
                (jni_str!("MODEL"), field_str(&merged_config.model)),
                (jni_str!("DEVICE"), field_str(&merged_config.device)),
                (jni_str!("PRODUCT"), field_str(&merged_config.product)),
                (jni_str!("HARDWARE"), field_str(&merged_config.hardware)),
                (jni_str!("BOARD"), field_str(&merged_config.board)),
                // API 29+ 存在；Build.SOC_MODEL 的属性来源是 ro.soc.model
                (jni_str!("SOC_MODEL"), field_str(&merged_config.soc_model)),
                (
                    jni_str!("FINGERPRINT"),
                    field_str(&merged_config.fingerprint),
                ),
                (jni_str!("ID"), field_str(&merged_config.build_id)),
                // Build.DISPLAY 的属性来源是 ro.build.display.id（单一属性，无分区副本）
                (jni_str!("DISPLAY"), field_str(&merged_config.display_id)),
            ],
        )
        .map_err(opaque_jni_error)?;

        fake_attestation_fields(jenv, &build_class, merged_config).map_err(opaque_jni_error)?;
        fake_version_fields(jenv, merged_config).map_err(opaque_jni_error)?;

        Ok(())
    })
    .resolve::<jni::errors::ThrowRuntimeExAndDefault>();
    Ok(())
}

/// 把 anyhow 错误折叠成 JNI 错误。`with_env` 的闭包只能返回 `jni::errors::Error`，
/// 外层 `resolve::<ThrowRuntimeExAndDefault>()` 只关心「有没有失败」。
fn opaque_jni_error(_: anyhow::Error) -> jni::errors::Error {
    jni::errors::Error::JniCall(jni::errors::JniError::Unknown)
}

/// 写入一组静态字符串字段；未配置（`None`）的字段跳过。
fn set_string_fields(
    env: &mut Env,
    class: &JClass,
    fields: &[(&JNIStr, Option<&str>)],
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
    env: &mut Env,
    build_class: &JClass,
    merged_config: &MergedAppConfig,
) -> anyhow::Result<()> {
    set_attestation_field(
        env,
        build_class,
        &[
            (
                jni_str!("MANUFACTURER_FOR_ATTESTATION"),
                field_str(&merged_config.manufacturer),
            ),
            (
                jni_str!("BRAND_FOR_ATTESTATION"),
                field_str(&merged_config.brand),
            ),
            (
                jni_str!("DEVICE_FOR_ATTESTATION"),
                field_str(&merged_config.device),
            ),
            (
                jni_str!("MODEL_FOR_ATTESTATION"),
                field_str(&merged_config.model),
            ),
            (
                jni_str!("PRODUCT_FOR_ATTESTATION"),
                field_str(&merged_config.product).or_else(|| field_str(&merged_config.name)),
            ),
        ],
    )
}

/// 写入「本 ROM 可能不存在」的 attestation 字段：未配置值或字段缺失时只记 debug 日志并跳过。
///
/// `get_static_field_id` 内部会捕获并清除 `NoSuchFieldError`（jni crate 行为），
/// 因此探测失败不会给后续 JNI 调用留下挂起异常。
fn set_attestation_field(
    env: &mut Env,
    build_class: &JClass,
    fields: &[(&JNIStr, Option<&str>)],
) -> anyhow::Result<()> {
    for (field_name, value) in fields {
        let Some(value) = value else {
            continue;
        };

        if env
            .get_static_field_id(build_class, field_name, jni_sig!("Ljava/lang/String;"))
            .is_err()
        {
            debug!(
                "Build.{} absent on this ROM, attestation fake skipped",
                field_name.to_str()
            );
            continue;
        }

        set_build_field(env, build_class, field_name, value)?;
    }

    Ok(())
}

fn fake_version_fields(env: &mut Env, merged_config: &MergedAppConfig) -> anyhow::Result<()> {
    let version_class = env
        .find_class(jni_str!("android/os/Build$VERSION"))
        .context("Failed to find Build.VERSION class")?;

    set_string_fields(
        env,
        &version_class,
        &[(
            jni_str!("RELEASE"),
            field_str(&merged_config.android_version),
        )],
    )?;

    // `__DELETE__`（NumberSetting::Delete）不伪装该字段：与字符串字段的
    // `__DELETE__` 语义一致——只由 delete_props 列表在 companion 侧删除属性，
    // Java 层字段保持系统原值。
    if let Some(sdk_int) = merged_config.sdk_int.and_then(NumberSetting::value) {
        set_build_int_field(env, &version_class, jni_str!("SDK_INT"), sdk_int as i32)?;
    }

    set_string_fields(
        env,
        &version_class,
        &[
            // Build.VERSION.INCREMENTAL 的属性来源是 ro.build.version.incremental
            (
                jni_str!("INCREMENTAL"),
                field_str(&merged_config.incremental),
            ),
            // Build.VERSION.SECURITY_PATCH 的属性来源是 ro.build.version.security_patch
            (
                jni_str!("SECURITY_PATCH"),
                field_str(&merged_config.security_patch),
            ),
        ],
    )?;

    Ok(())
}

fn set_build_field(
    env: &mut Env,
    build_class: &JClass,
    field_name: &JNIStr,
    value: &str,
) -> anyhow::Result<()> {
    let _field_id = env
        .get_static_field_id(build_class, field_name, jni_sig!("Ljava/lang/String;"))
        .with_context(|| "Failed to get field ID".to_string())?;

    let new_value = env
        .new_string(value)
        .with_context(|| format!("Failed to create string for {value}"))?;

    env.set_static_field(
        build_class,
        field_name,
        jni_sig!("Ljava/lang/String;"),
        JValue::Object(&new_value),
    )
    .with_context(|| "Failed to set field".to_string())?;

    Ok(())
}

fn set_build_int_field(
    env: &mut Env,
    build_class: &JClass,
    field_name: &JNIStr,
    value: i32,
) -> anyhow::Result<()> {
    let _field_id = env
        .get_static_field_id(build_class, field_name, jni_sig!("I"))
        .with_context(|| "Failed to get field ID".to_string())?;

    env.set_static_field(build_class, field_name, jni_sig!("I"), JValue::Int(value))
        .with_context(|| "Failed to set field".to_string())?;

    Ok(())
}
