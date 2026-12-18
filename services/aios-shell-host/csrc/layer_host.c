#include <gtk/gtk.h>
#include <gtk4-layer-shell.h>
#include <webkit/webkit.h>
#include <stdio.h>

typedef struct {
    const char *url;
    int layer_mode;
    int exclusive_zone;
} AiosShellContext;

static GtkLayerShellLayer map_layer_mode(int layer_mode) {
    switch (layer_mode) {
        case 0:
            return GTK_LAYER_SHELL_LAYER_BACKGROUND;
        case 1:
            return GTK_LAYER_SHELL_LAYER_BOTTOM;
        case 2:
            return GTK_LAYER_SHELL_LAYER_TOP;
        case 3:
        default:
            return GTK_LAYER_SHELL_LAYER_OVERLAY;
    }
}

static GdkMonitor *get_primary_monitor(void) {
    GdkDisplay *display = gdk_display_get_default();
    if (display == NULL) {
        return NULL;
    }
    GListModel *monitors = gdk_display_get_monitors(display);
    if (monitors == NULL || g_list_model_get_n_items(monitors) == 0) {
        return NULL;
    }
    return GDK_MONITOR(g_list_model_get_item(monitors, 0));
}

static void on_monitor_geometry_changed(GdkMonitor *monitor, GParamSpec *pspec, gpointer user_data) {
    (void)pspec;
    GtkWindow *window = GTK_WINDOW(user_data);
    GdkRectangle geom = { 0, 0, 0, 0 };
    gdk_monitor_get_geometry(monitor, &geom);
    if (geom.width > 0 && geom.height > 0) {
        gtk_window_set_default_size(window, geom.width, geom.height);
    }
}

static gboolean on_context_menu(
    WebKitWebView *web_view,
    WebKitContextMenu *context_menu,
    WebKitHitTestResult *hit_test_result,
    gpointer user_data
) {
    (void)web_view;
    (void)context_menu;
    (void)hit_test_result;
    (void)user_data;
    return TRUE;
}

static void on_activate(GtkApplication *app, gpointer user_data) {
    AiosShellContext *ctx = (AiosShellContext *)user_data;

    /* Single-instance guard: never spawn a second floating shell window. */
    GList *existing = gtk_application_get_windows(app);
    if (existing != NULL) {
        gtk_window_present(GTK_WINDOW(existing->data));
        return;
    }

    GtkWidget *window = gtk_application_window_new(app);
    gtk_window_set_title(GTK_WINDOW(window), "AIOS Ambient Shell");
    gtk_window_set_decorated(GTK_WINDOW(window), FALSE);
    gtk_window_set_resizable(GTK_WINDOW(window), TRUE);

    GdkMonitor *monitor = get_primary_monitor();
    GdkRectangle geom = { 0, 0, 1440, 900 };
    if (monitor != NULL) {
        gdk_monitor_get_geometry(monitor, &geom);
    }
    if (geom.width > 0 && geom.height > 0) {
        gtk_window_set_default_size(GTK_WINDOW(window), geom.width, geom.height);
    }

    gboolean layer_supported = gtk_layer_is_supported();
    fprintf(
        stderr,
        "[aios-shell-host] layer_shell_supported=%d monitor=%dx%d layer=%d exclusive_zone=%d\n",
        (int)layer_supported,
        geom.width,
        geom.height,
        ctx->layer_mode,
        ctx->exclusive_zone
    );

    if (layer_supported) {
        gtk_layer_init_for_window(GTK_WINDOW(window));
        if (monitor != NULL) {
            gtk_layer_set_monitor(GTK_WINDOW(window), monitor);
        }
        gtk_layer_set_namespace(GTK_WINDOW(window), "aios-ambient-shell");
        gtk_layer_set_layer(GTK_WINDOW(window), map_layer_mode(ctx->layer_mode));
        gtk_layer_set_anchor(GTK_WINDOW(window), GTK_LAYER_SHELL_EDGE_LEFT, TRUE);
        gtk_layer_set_anchor(GTK_WINDOW(window), GTK_LAYER_SHELL_EDGE_RIGHT, TRUE);
        gtk_layer_set_anchor(GTK_WINDOW(window), GTK_LAYER_SHELL_EDGE_TOP, TRUE);
        gtk_layer_set_anchor(GTK_WINDOW(window), GTK_LAYER_SHELL_EDGE_BOTTOM, TRUE);
        gtk_layer_set_margin(GTK_WINDOW(window), GTK_LAYER_SHELL_EDGE_LEFT, 0);
        gtk_layer_set_margin(GTK_WINDOW(window), GTK_LAYER_SHELL_EDGE_RIGHT, 0);
        gtk_layer_set_margin(GTK_WINDOW(window), GTK_LAYER_SHELL_EDGE_TOP, 0);
        gtk_layer_set_margin(GTK_WINDOW(window), GTK_LAYER_SHELL_EDGE_BOTTOM, 0);
        gtk_layer_set_keyboard_mode(GTK_WINDOW(window), GTK_LAYER_SHELL_KEYBOARD_MODE_ON_DEMAND);
        gtk_layer_set_exclusive_zone(GTK_WINDOW(window), ctx->exclusive_zone);
    } else {
        /* Fallback for compositors without zwlr_layer_shell_v1: always fill 100% fullscreen. */
        gtk_window_maximize(GTK_WINDOW(window));
        gtk_window_fullscreen(GTK_WINDOW(window));
    }

    if (monitor != NULL) {
        g_signal_connect_object(
            monitor,
            "notify::geometry",
            G_CALLBACK(on_monitor_geometry_changed),
            window,
            0
        );
        g_object_unref(monitor);
    }

    GtkWidget *webview_widget = webkit_web_view_new();
    gtk_widget_set_hexpand(webview_widget, TRUE);
    gtk_widget_set_vexpand(webview_widget, TRUE);
    gtk_widget_set_halign(webview_widget, GTK_ALIGN_FILL);
    gtk_widget_set_valign(webview_widget, GTK_ALIGN_FILL);

    WebKitWebView *webview = WEBKIT_WEB_VIEW(webview_widget);

    /* Daylight Aether canvas background (#edf3ff) to prevent black flash before first paint. */
    GdkRGBA bg = { 237.0 / 255.0, 243.0 / 255.0, 255.0 / 255.0, 1.0 };
    webkit_web_view_set_background_color(webview, &bg);
    g_signal_connect(webview, "context-menu", G_CALLBACK(on_context_menu), NULL);

    gtk_window_set_child(GTK_WINDOW(window), webview_widget);

    if (ctx->url != NULL && ctx->url[0] != '\0') {
        webkit_web_view_load_uri(webview, ctx->url);
    }

    gtk_window_present(GTK_WINDOW(window));
}

int aios_layer_host_check_support(void) {
    if (gtk_get_major_version() < 4) {
        return 0;
    }
    if (gtk_layer_get_major_version() < 1) {
        return 0;
    }
    if (webkit_get_major_version() < 2) {
        return 0;
    }
    return 1;
}

int aios_layer_host_run(const char *url, int layer_mode, int exclusive_zone) {
    if (url == NULL || url[0] == '\0') {
        return 1;
    }

    AiosShellContext ctx = {
        .url = url,
        .layer_mode = layer_mode,
        .exclusive_zone = exclusive_zone,
    };

    GtkApplication *app = gtk_application_new(
        "local.aios.AmbientShell",
        G_APPLICATION_DEFAULT_FLAGS
    );
    if (app == NULL) {
        return 1;
    }

    g_signal_connect(app, "activate", G_CALLBACK(on_activate), &ctx);
    int status = g_application_run(G_APPLICATION(app), 0, NULL);
    g_object_unref(app);
    return status;
}
