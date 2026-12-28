//! River's protocols and Minato's own one for looks, generated from their XML files (MIT licensed).
#![allow(dead_code, non_camel_case_types, unused_imports, unused_unsafe, unused_variables)]
#![allow(non_upper_case_globals, non_snake_case, missing_docs, clippy::all)]

macro_rules! protocol {
    ($name:ident, $path:literal, [$($needs:ident),*]) => {
        pub mod $name {
            use wayland_server;
            use wayland_server::protocol::*;
            $(use super::$needs::*;)*
            pub mod __interfaces {
                use wayland_server::protocol::__interfaces::*;
                $(use super::super::$needs::__interfaces::*;)*
                wayland_scanner::generate_interfaces!($path);
            }
            use self::__interfaces::*;
            wayland_scanner::generate_server_code!($path);
        }
    };
}
protocol!(wm, "protocols/river-window-management-v1.xml", []);
protocol!(keys, "protocols/river-xkb-bindings-v1.xml", [wm]);
protocol!(layers, "protocols/river-layer-shell-v1.xml", [wm]);
protocol!(devices, "protocols/river-input-management-v1.xml", []);
protocol!(looks, "protocols/minato-looks-v1.xml", [wm]);
