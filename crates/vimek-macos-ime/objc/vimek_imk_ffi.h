#ifndef VIMEK_IMK_FFI_H
#define VIMEK_IMK_FFI_H

#include <stdint.h>

#ifdef __cplusplus
extern "C" {
#endif

typedef struct VimekImkClient VimekImkClient;

enum {
    VIMEK_IMK_ACTION_PASS = 0,
    VIMEK_IMK_ACTION_SWALLOW = 1,
    VIMEK_IMK_ACTION_UPDATE_COMPOSITION = 2,
    VIMEK_IMK_ACTION_COMMIT = 3,
    VIMEK_IMK_ACTION_COMMIT_AND_PASS = 4,
    VIMEK_IMK_ACTION_REPLACE_AND_COMMIT = 5,
    VIMEK_IMK_ACTION_CANCEL_COMPOSITION = 6,
};

enum {
    VIMEK_IME_FLAG_SHIFT = 1 << 0,
    VIMEK_IME_FLAG_CAPS  = 1 << 1,
    VIMEK_IME_FLAG_CTRL  = 1 << 2,
    VIMEK_IME_FLAG_ALT   = 1 << 3,
    VIMEK_IME_FLAG_WIN   = 1 << 4,
};

typedef struct VimekImkAction {
    int32_t kind;
    char *text_utf8;
    uint32_t cursor_utf16;
    uint32_t delete_before_utf16;
    int32_t underline;
} VimekImkAction;

VimekImkClient *vimek_imk_client_new(void);
void vimek_imk_client_free(VimekImkClient *client);

int32_t vimek_imk_focus(
    VimekImkClient *client,
    uint32_t pid,
    const char *bundle_id,
    int64_t client_id,
    int32_t focused,
    int32_t editable,
    int32_t password,
    int32_t has_caret,
    int32_t left,
    int32_t top,
    int32_t right,
    int32_t bottom
);

int32_t vimek_imk_caret(
    VimekImkClient *client,
    uint32_t pid,
    const char *bundle_id,
    int32_t has_caret,
    int32_t left,
    int32_t top,
    int32_t right,
    int32_t bottom
);

VimekImkAction vimek_imk_handle_key(
    VimekImkClient *client,
    uint32_t pid,
    const char *bundle_id,
    int64_t client_id,
    uint16_t mac_keycode,
    uint8_t flags,
    int32_t repeat,
    int32_t editable,
    int32_t password,
    int32_t has_caret,
    int32_t left,
    int32_t top,
    int32_t right,
    int32_t bottom
);

void vimek_imk_composition_terminated(VimekImkClient *client);
void vimek_imk_reset(VimekImkClient *client);
void vimek_imk_action_free(VimekImkAction action);

#ifdef __cplusplus
}
#endif

#endif
