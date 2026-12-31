# Third-party software · Programas de terceros

Visión is released under [GPL-3.0](LICENSE). It includes or uses the work below, under its own licences.
Visión se publica con [GPL-3.0](LICENSE). Incluye o usa lo que sigue, con sus propias licencias.

| What | Licence | Where |
| --- | --- | --- |
| [Slint](https://slint.dev) | GPL-3.0, Slint Royalty-free 2.0 or commercial. Used here under GPL-3.0 | The window |
| [Geist](https://github.com/vercel/geist-font) | SIL Open Font License 1.1 | [`ventana/ui/LICENCIA-Geist.txt`](ventana/ui/LICENCIA-Geist.txt) |
| [sherpa-onnx](https://github.com/k2-fsa/sherpa-onnx) 2.0.4 | Apache-2.0 | `voz/sherpa-onnx-c-api.dll`. Changed: it loads `vision-ort1.dll` instead of `onnxruntime.dll` |
| [ONNX Runtime](https://github.com/microsoft/onnxruntime) | MIT | `voz/vision-ort1.dll`. Renamed, otherwise unchanged |
| [Silero VAD](https://github.com/snakers4/silero-vad) | MIT | `voz/silero_vad.onnx` |
| [Parakeet TDT 0.6B v3](https://huggingface.co/nvidia/parakeet-tdt-0.6b-v3), NVIDIA, converted by k2-fsa | CC BY 4.0 | Not included: downloaded if the person asks |

Full texts for the speech libraries: [`voz/LICENCIAS.txt`](voz/LICENCIAS.txt).

**Rust crates.** The exact list is in [`Cargo.lock`](Cargo.lock). The licences of those built into the Windows program:

- **(MIT OR Apache-2.0) AND Unicode-3.0**: unicode-ident, unicode-normalization
- **0BSD OR MIT OR Apache-2.0**: adler2
- **Apache-2.0**: accesskit_winit, codespan-reporting, glutin, glutin_egl_sys, glutin_wgl_sys, spirv, unicode-linebreak, winit
- **Apache-2.0 / MIT**: fnv
- **Apache-2.0 AND MIT**: dpi
- **Apache-2.0 OR MIT**: bit-set, bit-vec, equivalent, fontique, idna_adapter, indexmap, kurbo, linebender_resource_handle, muda, no_std_io2, parlance, parley, parley_data, parley_engine, pin-project, pin-project-internal, pin-project-lite, portable-atomic, resvg, simplecss, spin_on, svgtypes, swash, usvg, utf8_iter, utf_types, uuid, yazi, zeno
- **Apache-2.0/MIT**: rustc-hash
- **BSD-2-Clause**: arrayref, av1-grain, rav1e, v_frame
- **BSD-2-Clause OR Apache-2.0 OR MIT**: zerocopy, zerocopy-derive
- **BSD-3-Clause**: avif-serialize, exr, lebe, ravif, tiny-skia, tiny-skia-path
- **BSD-3-Clause OR Apache-2.0**: moxcms, pxfm
- **BSD-3-Clause OR MIT OR Apache-2.0**: num_enum, num_enum_derive
- **BSL-1.0**: clipboard-win, error-code
- **CC0-1.0 OR Apache-2.0**: imgref
- **GPL-3.0-only OR LicenseRef-Slint-Royalty-free-2.0 OR LicenseRef-Slint-Software-3.0**: i-slint-backend-selector, i-slint-backend-testing, i-slint-backend-winit, i-slint-common, i-slint-compiler, i-slint-core, i-slint-core-macros, i-slint-renderer-femtovg, i-slint-renderer-skia, i-slint-renderer-software, slint, slint-macros
- **ISC**: libloading
- **MIT**: aligned-vec, arg_enum_proc_macro, av-scenechange, bincode, bytes, clru, color_quant, convert_case, derive_more, derive_more-impl, equator, equator-macro, fax, float-cmp, fontdb, glutin-winit, harfrust, imagesize, libm, libsqlite3-sys, loop9, maybe-rayon, memoffset, minisign-verify, natord, new_debug_unreachable, nom, noop_proc_macro, ordered-float, parley_emoji, pico-args, pin-weak, pulldown-cmark, rgb, rspolib, rusqlite, simd-adler32, simd_helpers, skia-bindings, skia-safe, slab, strict-num, strum, strum_macros, synstructure, taffy, tiff, tracing, tracing-attributes, tracing-core, winnow, winreg, xmlwriter, y4m, zmij
- **MIT OR Apache-2.0**: accesskit, accesskit_consumer, accesskit_windows, adler32furious, aligned, allocator-api2, annotate-snippets, anstyle, anyhow, arboard, arrayvec, as-slice, ash, base64, bit_field, bitflags, borsh, bumpalo, by_address, bzip2, cfg-if, chrono, const-field-offset, const-field-offset-macro, countme, crc32fast, critical-section, crossbeam-channel, crossbeam-deque, crossbeam-epoch, crossbeam-utils, data-url, displaydoc, document-features, either, euclid, fdeflate, femtovg, field-offset, flate2, font-types, form_urlencoded, gif, gpu-allocator, half, hashbrown, hashlink, heck, htmlparser, idna, image, image-webp, itertools, itoa, keyboard-types, lazy_static, libc, litrs, lock_api, log, lyon_algorithms, lyon_extra, lyon_geom, lyon_path, memmap2, multiversion, multiversion-macros, naga, naga-types, num-bigint, num-derive, num-integer, num-rational, num-traits, once_cell, parking_lot, parking_lot_core, paste, pastey, percent-encoding, pin-utils, png, polycool, presser, proc-macro-crate, proc-macro2, profiling, profiling-procmacros, quote, range-alloc, rayon, rayon-core, read-fonts, renderdoc-sys, rowan, roxmltree, rustversion, scopeguard, serde, serde_core, serde_derive, serde_json, siphasher, sirocco, skrifa, smallvec, smol_str, snafu, snafu-derive, softbuffer, stable_deref_trait, static_assertions, syn, sys-locale, tar, target-features, text-size, thiserror, thiserror-impl, toml_datetime, toml_edit, toml_parser, toml_writer, typed-index-collections, unicase, unicode-bidi, unicode-script, unicode-segmentation, unicode-width, unicode-xid, unty, url, vtable, vtable-macro, wasm-bindgen, wasm-bindgen-macro, wasm-bindgen-macro-support, wasm-bindgen-shared, webbrowser, weezl, wgpu, wgpu-core, wgpu-core-deps-windows-linux-android, wgpu-hal, wgpu-naga-bridge, wgpu-types, windows, windows-collections, windows-core, windows-future, windows-implement, windows-interface, windows-link, windows-numerics, windows-result, windows-strings, windows-sys, windows-targets, windows-threading, windows_x86_64_gnu
- **MIT OR Apache-2.0 OR Zlib**: cursor-icon, glow, raw-window-handle, zune-core, zune-inflate, zune-jpeg
- **MIT OR Zlib OR Apache-2.0**: miniz_oxide
- **MIT/Apache-2.0**: bitstream-io, fallible-iterator, fallible-streaming-iterator, filetime, qoi, quick-error, scoped-tls-hkt, unicode-vo
- **Unicode-3.0**: fixed_decimal, icu_collections, icu_decimal, icu_decimal_data, icu_locale_core, icu_locale_fallback, icu_locale_fallback_data, icu_normalizer, icu_normalizer_data, icu_plurals, icu_plurals_data, icu_properties, icu_properties_data, icu_provider, icu_segmenter, icu_segmenter_data, litemap, potential_utf, tinystr, writeable, yoke, yoke-derive, zerofrom, zerofrom-derive, zerotrie, zerovec, zerovec-derive
- **Unlicense OR MIT**: byteorder-lite, memchr
- **Zlib**: foldhash, slotmap, zlib-rs
- **Zlib OR Apache-2.0 OR MIT**: bytemuck, bytemuck_derive, tinyvec
- **bzip2-1.0.6**: libbz2-rs-sys

Windows, YouTube, Spotify, Discord, Steam, NVIDIA and other names belong to their owners. Visión is not affiliated with any of them.
