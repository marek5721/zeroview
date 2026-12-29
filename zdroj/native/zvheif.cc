// ZeroView – tenká vrstva nad libheif: paměť dovnitř, hotové body ven.
#include <libheif/heif.h>
#include <cstdint>
#include <cstdlib>
#include <cstring>
#include <new>

#ifdef _WIN32
#define API extern "C" __declspec(dllexport)
#else
#define API extern "C" __attribute__((visibility("default")))
#endif

struct ZvHeif {
  uint32_t width, height;
  uint32_t bits;        // 8 → RGBA8, jinak RGBA16 (little endian) s tímto počtem platných bitů
  uint32_t has_alpha, premultiplied;
  uint32_t primaries, transfer; // čísla podle CICP, 2 = neuvedeno
  uint8_t* pixels; size_t pixels_len;
  uint8_t* icc; size_t icc_len;
};

API void zv_heif_free(ZvHeif* o) { free(o->pixels); free(o->icc); o->pixels = o->icc = nullptr; }

// 0 = v pořádku, 1 = nejde přečíst, 2 = moc velké
static int decode(const uint8_t* data, size_t len, uint64_t max_pixels, int threads, ZvHeif* o, heif_context* ctx,
                  heif_image_handle*& h, heif_image*& img) {
  if (heif_security_limits* l = heif_context_get_security_limits(ctx)) l->max_image_size_pixels = max_pixels;
  heif_context_set_max_decoding_threads(ctx, threads);
  if (heif_context_read_from_memory_without_copy(ctx, data, len, nullptr).code != heif_error_Ok) return 1;
  if (heif_context_get_primary_image_handle(ctx, &h).code != heif_error_Ok) return 1;
  int w = heif_image_handle_get_width(h), hh = heif_image_handle_get_height(h);
  if (w <= 0 || hh <= 0) return 1;
  if ((uint64_t)w * hh > max_pixels) return 2;
  o->has_alpha = heif_image_handle_has_alpha_channel(h);
  o->premultiplied = heif_image_handle_is_premultiplied_alpha(h);
  o->bits = heif_image_handle_get_luma_bits_per_pixel(h) > 8 ? 16 : 8;
  o->primaries = o->transfer = 2;

  size_t n = heif_image_handle_get_raw_color_profile_size(h);
  auto type = heif_image_handle_get_color_profile_type(h);
  if (n > 0 && n < (16u << 20) && (type == heif_color_profile_type_prof || type == heif_color_profile_type_rICC)) {
    o->icc = (uint8_t*)malloc(n);
    if (o->icc && heif_image_handle_get_raw_color_profile(h, o->icc).code == heif_error_Ok) o->icc_len = n;
  }
  heif_decoding_options* opt = heif_decoding_options_alloc();
  opt->ignore_transformations = 0; // otočení je uvnitř souboru, provede ho knihovna
  opt->convert_hdr_to_8bit = 0;
  heif_error e = heif_decode_image(h, &img, heif_colorspace_RGB,
      o->bits == 8 ? heif_chroma_interleaved_RGBA : heif_chroma_interleaved_RRGGBBAA_LE, opt);
  heif_decoding_options_free(opt);
  if (e.code != heif_error_Ok) return 1;

  heif_color_profile_nclx* nclx = nullptr;
  if (heif_image_handle_get_nclx_color_profile(h, &nclx).code == heif_error_Ok && nclx) {
    o->primaries = nclx->color_primaries; o->transfer = nclx->transfer_characteristics;
    heif_nclx_color_profile_free(nclx);
  }
  w = heif_image_get_width(img, heif_channel_interleaved); hh = heif_image_get_height(img, heif_channel_interleaved);
  if (w <= 0 || hh <= 0 || (uint64_t)w * hh > max_pixels) return 1;
  if (o->bits != 8) o->bits = heif_image_get_bits_per_pixel_range(img, heif_channel_interleaved);
  size_t row = (size_t)w * (o->bits == 8 ? 4 : 8), stride = 0;
  const uint8_t* p = heif_image_get_plane_readonly2(img, heif_channel_interleaved, &stride);
  if (!p || stride < row) return 1;
  o->pixels = (uint8_t*)malloc(row * hh);
  if (!o->pixels) return 2;
  for (int y = 0; y < hh; y++) memcpy(o->pixels + row * y, p + stride * y, row);
  o->pixels_len = row * hh; o->width = w; o->height = hh;
  return 0;
}

API int zv_heif_decode(const uint8_t* data, size_t len, uint64_t max_pixels, int threads, ZvHeif* o) {
  memset(o, 0, sizeof *o);
  int r = 1;
  heif_context* ctx = nullptr; heif_image_handle* h = nullptr; heif_image* img = nullptr;
  try {
    heif_init(nullptr);
    ctx = heif_context_alloc();
    if (ctx) r = decode(data, len, max_pixels, threads, o, ctx, h, img);
  } catch (const std::bad_alloc&) { r = 2; } catch (...) { r = 1; }
  if (img) heif_image_release(img);
  if (h) heif_image_handle_release(h);
  if (ctx) heif_context_free(ctx);
  if (r) zv_heif_free(o);
  return r;
}
