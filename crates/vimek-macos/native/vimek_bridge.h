#ifndef VIMEK_MACOS_BRIDGE_H
#define VIMEK_MACOS_BRIDGE_H

#include <stddef.h>
#include <stdint.h>

#ifdef __cplusplus
extern "C" {
#endif

typedef struct VimekAxFocusInfo {
    int64_t focus_id;
    int32_t is_password;
    int32_t has_caret;
    int32_t caret_l;
    int32_t caret_t;
    int32_t caret_r;
    int32_t caret_b;
    char *role;
    char *subrole;
    char *identifier;
    char *title;
    char *description;
    int64_t sel_location;
    int64_t sel_length;
    int64_t text_length;
} VimekAxFocusInfo;

typedef struct VimekHttpResult {
    int32_t status;
    uint8_t *body;
    size_t body_len;
} VimekHttpResult;

typedef void (*VimekProgressCallback)(uint64_t downloaded_bytes, void *user_data);

// Rust callbacks invoked from Objective-C.
int32_t vimek_rust_on_key_event(int32_t event_type, uint16_t keycode, uint64_t flags, int32_t is_repeat);
void vimek_rust_on_mouse_event(int32_t button, int32_t is_down);
void vimek_rust_on_menu_action(int32_t action_id, int32_t arg);
void vimek_rust_on_active_app(uint32_t pid, const char *bundle_id, const char *app_name);
void vimek_rust_on_input_source(int32_t is_english, int32_t is_vimek_imk);
void vimek_rust_on_popup_click(int32_t index);
void vimek_rust_on_theme_change(int32_t app_dark, int32_t menu_dark);
void vimek_rust_on_accessibility_changed(int32_t trusted);
void vimek_rust_on_save_timer(void);
void vimek_rust_drain_events(void);

// app_tray.m
void vimek_mac_app_init(int32_t is_resident);
void vimek_mac_app_run(void);
void vimek_mac_app_stop(void);
void vimek_mac_wake_main(void);
void vimek_mac_tray_update(
    int32_t vietnamese,
    const uint8_t *rgba,
    int32_t width,
    int32_t height,
    const char *tooltip_utf8,
    const char *menu_json_utf8
);
void vimek_mac_notify_update(const char *title_utf8, const char *body_utf8);
void vimek_mac_beep(void);
int32_t vimek_mac_is_dark(void);
int32_t vimek_mac_menu_bar_is_dark(void);
char *vimek_mac_clipboard_get(void);
int32_t vimek_mac_clipboard_set(const char *utf8);
void vimek_mac_string_free(char *ptr);
void vimek_mac_bytes_free(uint8_t *ptr);
int32_t vimek_mac_open_url(const char *utf8);
int32_t vimek_mac_open_accessibility_settings(void);
void vimek_mac_refresh_active_app(void);
void vimek_mac_schedule_save_timer(uint32_t ms);
void vimek_mac_activate_settings_window(void);
char *vimek_mac_bundle_id_of_app(const char *app_path_utf8);

// event_tap.m
int32_t vimek_mac_accessibility_trusted(int32_t prompt);
int32_t vimek_mac_is_secure_input(void);
int32_t vimek_mac_key_is_down(uint16_t mac_keycode);
int32_t vimek_mac_mouse_location(int32_t *out_x, int32_t *out_y);
void vimek_mac_event_tap_run(void);
void vimek_mac_event_tap_stop(void);
void vimek_mac_send_delete_selection(void);
void vimek_mac_send_backspaces(uint32_t count);
void vimek_mac_send_unicode_chunk(const uint16_t *utf16, uint32_t len);
void vimek_mac_send_key(uint16_t mac_keycode, uint64_t flags, int32_t down_only);

// ax_system.m
int32_t vimek_mac_ax_focused_info(VimekAxFocusInfo *out);
void vimek_mac_ax_focus_info_free(VimekAxFocusInfo *info);
char *vimek_mac_ax_text_before_caret(uint32_t max_chars);
int32_t vimek_mac_tis_register(const char *app_path_utf8);
int32_t vimek_mac_tis_set_enabled(const char *source_id_utf8, int32_t enabled);
int32_t vimek_mac_tis_select(const char *source_id_utf8);
int32_t vimek_mac_tis_status(const char *source_id_utf8);

// popup.m
void vimek_mac_popup_show(
    const char *json_utf8,
    int32_t caret_l,
    int32_t caret_t,
    int32_t caret_r,
    int32_t caret_b,
    int32_t dark
);
void vimek_mac_popup_move(int32_t caret_l, int32_t caret_t, int32_t caret_r, int32_t caret_b);
void vimek_mac_popup_hide(void);

// net_security.m
int32_t vimek_mac_http_request(
    const char *method,
    const char *url,
    const char *headers_json,
    const uint8_t *body,
    size_t body_len,
    size_t max_bytes,
    uint32_t timeout_ms,
    VimekHttpResult *out
);
int32_t vimek_mac_http_download(
    const char *url,
    const char *dest_path,
    VimekProgressCallback progress_cb,
    void *user_data,
    uint32_t timeout_ms
);
int32_t vimek_mac_protect_data(
    const uint8_t *plain,
    size_t len,
    uint8_t **out_ptr,
    size_t *out_len
);
int32_t vimek_mac_unprotect_data(
    const uint8_t *sealed,
    size_t len,
    uint8_t **out_ptr,
    size_t *out_len
);
int32_t vimek_mac_random_bytes(uint8_t *buf, size_t len);
char *vimek_mac_dlopen_probe(const char *path_utf8);

#ifdef __cplusplus
}
#endif

#endif
