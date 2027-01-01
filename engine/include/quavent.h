/* SPDX-License-Identifier: MPL-2.0 */
#ifndef QUAVENT_H
#define QUAVENT_H
#include <stddef.h>
#include <stdint.h>
#ifdef __cplusplus
extern "C" {
#endif

typedef struct { uint8_t *data; size_t len; } quavent_buffer;

/* Girdiler UTF-8. language: mesajların dili, 0 İngilizce, 1 Türkçe. 0: başarılı, message uyarıları taşır. 1: hata, message nedeni taşır.
   2: boş işaretçi, çıktılara yazılmaz. 0 ve 1'de iki çıktı da quavent_free ile bırakılır. */
int32_t quavent_render_pdf(const uint8_t *report, size_t report_len,
                           const uint8_t *data, size_t data_len, int32_t language,
                           quavent_buffer *pdf, quavent_buffer *message);
/* Bir TTF dosyasını sonraki raporlara açar. Dönüş ve message yukarıdaki gibidir. */
int32_t quavent_add_font(const uint8_t *font, size_t font_len, int32_t language, quavent_buffer *message);
void quavent_free(quavent_buffer buffer);

#ifdef __cplusplus
}
#endif
#endif
