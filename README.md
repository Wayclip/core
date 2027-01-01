## `wayclip-core`

[![Crates.io](https://img.shields.io/crates/v/wayclip-core.svg)](https://crates.io/crates/wayclip-core)
[![Docs.rs](https://docs.rs/wayclip-core/badge.svg)](https://docs.rs/wayclip-core)
[![License: MIT](https://img.shields.io/badge/License-MIT-yellow.svg)](https://opensource.org/licenses/MIT)

The crate `wayclip-core` is used by the [Wayclip](https://github.com/Wayclip/) ecosystem.
This library provides useful types, models, and methods for the API & APP to use.

> **Note:** This is an internal foundation library intended for use by `wayclip-cli` and related Wayclip applications. It is not designed to be used as a standalone application.

## Libraries Required

| Package Name                 | Required? | Minimum Version | Notes                                             |
| ---------------------------- | --------- | --------------- | ------------------------------------------------- |
| `gstreamer-1.0`              | Yes       | `>= 1.14`       | Required by `gstreamer`                            |
| `gstreamer-plugins-base-1.0` | Yes       | `>= 1.14`       | Required by `gstreamer-pbutils`                    |
| `ffmpeg`                     | Yes       | `>= 4.4`        | Used by trim and fallback preview commands         |
| `libudev`                    | Yes       | `>= 199`        | Required by `gilrs`                                |
| `alsa-lib`                   | No        | `>= 1.0.27`     | Required with `errors` / `daemon` (via `rodio`)    |
| `openssl`                    | No        | `>= 1.1.1`      | Required with `openapi` (via `sea-orm`/native-tls) |
| `libpipewire-0.3`            | No        | `>= 0.3.0`      | Required with `errors` / `daemon`                  |

## Platforms supported

| Platform        | Status     |
| --------------- | ---------- |
| Linux (Wayland) | Supported  |
| Linux (X11)     | Supported  |
| Windows         | Not Tested |
| MacOS           | Not Tested |

## Feature flags

| Feature Flag | Description                                                                                          | Default |
| ------------ | ---------------------------------------------------------------------------------------------------- | ------- |
| `openapi`    | Enables the generation of [`utoipa`](https://docs.rs/utoipa/latest/utoipa/) types for use in OpenAPI | No      |
| `daemon`     | Enables daemon-facing models and methods (PipeWire, notifications, doctor, D-Bus client)             | No      |
| `errors`     | Expands the available error variants in `WayclipError` — accounts for heavier crates                 | No      |

## License

This project is licensed under the [MIT License](LICENSE.md).
