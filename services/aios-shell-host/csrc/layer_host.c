#include <gtk/gtk.h>
#include <gtk4-layer-shell.h>
#include <webkit/webkit.h>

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

static void on_activate(GtkApplication *app, gpointer user_data) {
    AiosShellContext *ctx = (AiosShellContext *)user_data;

    GtkWidget *window = gtk_application_window_new(app);
    gtk_window_set_title(GTK_WINDOW(window), "AIOS Ambient Shell");
    gtk_window_set_decorated(GTK_WINDOW(window), FALSE);

    gtk_layer_init_for_window(GTK_WINDOW(window));
    gtk_layer_set_namespace(GTK_WINDOW(window), "aios-ambient-shell");
    gtk_layer_set_layer(GTK_WINDOW(window), map_layer_mode(ctx->layer_mode));
    gtk_layer_set_anchor(GTK_WINDOW(window), GTK_LAYER_SHELL_EDGE_LEFT, TRUE);
    gtk_layer_set_anchor(GTK_WINDOW(window), GTK_LAYER_SHELL_EDGE_RIGHT, TRUE);
    gtk_layer_set_anchor(GTK_WINDOW(window), GTK_LAYER_SHELL_EDGE_TOP, TRUE);
    gtk_layer_set_anchor(GTK_WINDOW(window), GTK_LAYER_SHELL_EDGE_BOTTOM, TRUE);
    gtk_layer_set_keyboard_mode(GTK_WINDOW(window), GTK_LAYER_SHELL_KEYBOARD_MODE_ON_DEMAND);
    gtk_layer_set_exclusive_zone(GTK_WINDOW(window), ctx->exclusive_zone);

    GtkWidget *webview_widget = webkit_web_view_new();
    WebKitWebView *webview = WEBKIT_WEB_VIEW(webview_widget);

    /* Dark ambient canvas background (#080a0f) to prevent white flash before first paint. */
    GdkRGBA bg = { 8.0 / 255.0, 10.0 / 255.0, 15.0 / 255.0, 1.0 };
    webkit_web_view_set_background_color(webview, &bg);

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
