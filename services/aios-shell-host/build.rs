fn main() {
    println!("cargo:rerun-if-changed=csrc/layer_host.c");

    // Discover include paths first without emitting link flags yet, so that
    // `libaios_layer_host.a` appears *before* the shared GTK/WebKit libraries
    // on the GNU ld command line.
    let mut no_meta = pkg_config::Config::new();
    no_meta.cargo_metadata(false);

    let layer_shell_inc = no_meta
        .probe("gtk4-layer-shell-0")
        .expect("failed to probe gtk4-layer-shell-0 via pkg-config");
    let webkit_inc = no_meta
        .probe("webkitgtk-6.0")
        .expect("failed to probe webkitgtk-6.0 via pkg-config");
    let gtk4_inc = no_meta
        .probe("gtk4")
        .expect("failed to probe gtk4 via pkg-config");

    let mut build = cc::Build::new();
    build.file("csrc/layer_host.c");
    build.flag_if_supported("-Wall");
    build.flag_if_supported("-Wextra");
    build.flag_if_supported("-Werror");

    for path in layer_shell_inc
        .include_paths
        .iter()
        .chain(webkit_inc.include_paths.iter())
        .chain(gtk4_inc.include_paths.iter())
    {
        build.include(path);
    }

    build.compile("aios_layer_host");

    // Now emit pkg-config linker flags in dependency order:
    // gtk4-layer-shell-0 before gtk4 / wayland.
    pkg_config::Config::new()
        .probe("gtk4-layer-shell-0")
        .expect("failed to emit link flags for gtk4-layer-shell-0");
    pkg_config::Config::new()
        .probe("webkitgtk-6.0")
        .expect("failed to emit link flags for webkitgtk-6.0");
    pkg_config::Config::new()
        .probe("gtk4")
        .expect("failed to emit link flags for gtk4");
}
