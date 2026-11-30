// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (c) 2025-2026 Seyud
// Device Faker: https://github.com/Seyud/device_faker

//! 密度（`wm density`）读写与恢复。

pub(super) fn run_wm_density(args: &[&str]) -> anyhow::Result<String> {
    let mut command = std::process::Command::new("/system/bin/wm");
    command.arg("density").args(args);

    let output =
        match command.output() {
            Ok(output) => output,
            Err(first_error) => {
                // Some root environments expose Android tools through PATH only.
                let mut fallback = std::process::Command::new("wm");
                fallback.arg("density").args(args).output().map_err(|second_error| {
                anyhow::anyhow!(
                    "failed to execute /system/bin/wm ({first_error}) or wm ({second_error})"
                )
            })?
            }
        };

    let stdout = String::from_utf8_lossy(&output.stdout);
    let stderr = String::from_utf8_lossy(&output.stderr);
    if !output.status.success() {
        anyhow::bail!(
            "wm density {:?} failed with status {}: {}",
            args,
            output.status,
            stderr.trim()
        );
    }

    let mut text = stdout.into_owned();
    if !stderr.trim().is_empty() {
        if !text.ends_with('\n') {
            text.push('\n');
        }
        text.push_str(&stderr);
    }
    Ok(text)
}

pub(super) fn query_density_override() -> anyhow::Result<Option<u32>> {
    let output = run_wm_density(&[])?;
    for line in output.lines() {
        let Some((label, value)) = line.split_once(':') else {
            continue;
        };
        if !label.trim().eq_ignore_ascii_case("override density") {
            continue;
        }

        let value = value.trim();
        if value.is_empty() || value.eq_ignore_ascii_case("reset") || value == "0" {
            return Ok(None);
        }

        let density = value
            .parse::<u32>()
            .map_err(|e| anyhow::anyhow!("invalid Override density value '{value}': {e}"))?;
        return Ok(Some(density));
    }

    // AOSP omits the Override density line when no override is active.
    Ok(None)
}

pub(super) fn set_density(density: Option<u32>) -> anyhow::Result<()> {
    let density_string;
    let args = if let Some(density) = density {
        density_string = density.to_string();
        vec![density_string.as_str()]
    } else {
        vec!["reset"]
    };
    run_wm_density(&args).map(|_| ())
}

pub(super) fn restore_density(original_density: Option<u32>) -> anyhow::Result<()> {
    set_density(original_density)
}
