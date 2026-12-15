/*
 * Linux Spatial Audio as AudioFlinger's mixer: the C ABI of liblsa_af
 * (the lsa-af crate). See docs/design.md.
 *
 * Threads:
 *  - setup calls (binder threads, or the mixer thread between renders, under
 *    AudioFlinger's thread lock) may allocate;
 *  - mixer-thread calls never allocate, free, lock or do I/O (a futex wake of
 *    LSA's manager thread when it needs something);
 *  - control calls take any thread and only store values. The hinge angle and
 *    the fold state are kept and reported in the status: nothing that is
 *    rendered follows them.
 * Every call catches Rust panics: a caught panic does nothing that call.
 */
#ifndef LSA_AF_H
#define LSA_AF_H

#include <stddef.h>
#include <stdint.h>

#ifdef __cplusplus
extern "C" {
#endif

typedef struct lsa_thread lsa_thread;

/* lsa_source_attach / lsa_source_flags */
#define LSA_F_ACTIVE   1u /* AudioMixer wrote the slot this cycle */
#define LSA_F_ELIGIBLE 2u /* the track may be spatialized */

/* lsa_set_device_mode: the framework's mode for a device type */
#define LSA_MODE_BINAURAL   0
#define LSA_MODE_TRANSAURAL 1

/* lsa_set_parameter / lsa_get_parameter keys (the LSA app) */
#define LSA_KEY_PUT    0x4C534101u /* u64 total, u64 offset, u16 path length, path, data */
#define LSA_KEY_DELETE 0x4C534102u /* path */
#define LSA_KEY_COMMIT 0x4C534103u /* the settings apply */
/* lsa_set_parameter keys of the framework itself (system_server's SpatializerHelper, through
 * ISpatializer.setParameter): they set LSA's control block at once. */
#define LSA_KEY_DEVICE_MODE 0x4C534110u /* u32 device type (audio_devices_t), i32 mode (LSA_MODE_*,
                                           or -1: none): the mode of the device media plays on as the
                                           framework knows it; it stands above lsa_set_device_mode's
                                           for that type until it is -1 */
#define LSA_KEY_STEREO      0x4C534111u /* u8 0 or 1: the stereo toggle (as lsa_set_stereo) */
#define LSA_KEY_STATUS 0x4C534180u /* get: the status text */
#define LSA_KEY_GET    0x4C534181u /* get: a settings or curve file (value: its path) */

/* ----- setup ----- */

/* Once per process: where settings, curves, SOFA imports and the HRTF cache
 * live, and the HRTF set the settings default to. 0 or -1. */
int32_t lsa_global_init(const char *data_dir, const char *default_sofa);

/* A mixer thread: its id (status), rate, frames per mix cycle (the most
 * lsa_render takes), output channel mask, and the device it plays into now
 * (audio_devices_t, and its address: may be NULL). NULL before
 * lsa_global_init, or for an output mask LSA does not render. */
lsa_thread *lsa_thread_create(uint32_t id, uint32_t rate, uint32_t frames, uint32_t out_mask,
                              uint32_t device_type, const char *address);

/* A new rate or output mask (between renders). -1: more frames than the
 * thread was made for (destroy it and create a new one). */
int32_t lsa_thread_reconfig(lsa_thread *t, uint32_t rate, uint32_t frames, uint32_t out_mask);

/* No call on the thread follows. Its engines and slots are freed on LSA's
 * manager thread. */
void lsa_thread_destroy(lsa_thread *t);

/* A source (a track, or a session chain's output) of this channel mask
 * (positional, up to 26 positions; ACN up to order 7). *slot receives its
 * buffer, LSA's: frames x channels interleaved float, which AudioMixer
 * writes each cycle (MIXER_FORMAT float, MIXER_CHANNEL_MASK the source's).
 * flags: LSA_F_ELIGIBLE. Returns the source's index, or -1: a mask LSA does
 * not take (keep the stock path). */
int32_t lsa_source_attach(lsa_thread *t, uint32_t channel_mask, uint32_t flags, float **slot);

/* ----- object-based audio ----- */

/* A decoder's objects, taken in as they are: per access unit the objects as mono planes (each
 * object's samples one after the other) and the commits that say where each object is. Nothing
 * of it is copied: the planes are read where they lie, once, by the object encoder's kernel. */

/* Where an object is and how loud, from a frame of its unit on (the layout of OpenJOC's
 * openjoc_object_commit: a decoder's commits are handed on as they are). */
typedef struct lsa_object_commit {
    uint32_t frame;   /* the unit's frame from which this holds */
    uint16_t object;  /* the object's plane */
    uint8_t speaker;  /* a bed channel: the speaker it is (1 FL, 2 FR, 3 FC, 4 side left, 5 side
                         right, 6 back left, 7 back right, 8 wide left, 9 wide right, 10 top front
                         left, 11 top front right, 12 top side left, 13 top side right, 14 top back
                         left, 15 top back right): it is where LSA has that speaker. 0: an object */
    uint8_t reserved;
    float x, y, z;    /* the place as the listener has it: x right, y up, z back (its direction counts) */
    float gain;       /* linear */
    uint32_t ramp;    /* the frames over which the object gets there, in a straight line */
} lsa_object_commit;

/* One piece of a unit, for the cycle being mixed. */
typedef struct lsa_object_segment {
    const float *planes;              /* the unit's planes: plane k starts k * plane_stride floats in */
    const lsa_object_commit *commits; /* the unit's commits, in the order of their frames */
    uint32_t plane_stride;            /* floats from one plane's start to the next's */
    uint32_t first;                   /* the first of the unit's frames this piece plays */
    uint32_t frames;                  /* how many */
    uint32_t n_commits;
    uint16_t objects;                 /* the planes that are objects (the first ones; at most 32) */
    uint16_t lfe;                     /* the LFE's plane, at the level it has in the scene's
                                         omnidirectional channel (-6 dB), or 0xffff */
} lsa_object_segment;

/* An object source for the thread: one a thread. 0, or -1. Setup. */
int32_t lsa_objects_attach(lsa_thread *t);
/* It is gone: no lsa_objects_feed follows. */
void lsa_objects_detach(lsa_thread *t);
/* The mixer thread, per cycle, before lsa_render: the n pieces this cycle plays, in order (their
 * frames add up to the cycle's), the source's gain, and fade (not 0: the objects take over from
 * something that played in their place, and come in over 20 ms). Read during the cycle's
 * lsa_render. 1 when that render plays them; 0 when it does not (spatialization is off for the
 * device, or the objects' engine is not there yet): the caller plays what it has in their place. */
int32_t lsa_objects_feed(lsa_thread *t, const lsa_object_segment *segments, uint32_t n, float gain,
                         int32_t fade);

/* ----- the mixer thread ----- */

/* The source is gone. Remove the track from AudioMixer first: nothing may
 * write the slot after this call. */
void lsa_source_detach(lsa_thread *t, int32_t source);

/* Per cycle, for each source AudioMixer wrote: LSA_F_ACTIVE, and
 * LSA_F_ELIGIBLE if it may be spatialized now. */
void lsa_source_flags(lsa_thread *t, int32_t source, uint32_t flags);

/* The cycle's sources rendered and added into out: frames frames of stride
 * floats, the output's channels first (haptic channels after them are left
 * alone). */
void lsa_render(lsa_thread *t, uint32_t frames, float *out, uint32_t stride);

/* The thread's devices: types (audio_devices_t) and addresses (may be NULL). */
void lsa_device_changed(lsa_thread *t, const uint32_t *types, const char *const *addresses, uint32_t n);

/* The thread goes to standby: its engines start over (nothing played
 * before comes out after). */
void lsa_standby(lsa_thread *t);

/* The latency LSA adds on the thread, in frames. */
uint32_t lsa_thread_latency(const lsa_thread *t);

/* ----- control ----- */

void lsa_set_level(int32_t level);                 /* Spatialization::Level */
void lsa_set_head_tracking_mode(int32_t mode);     /* HeadTracking::Mode */
void lsa_set_head_pose(const float pose[6]);       /* head-to-stage: tx ty tz rx ry rz */
void lsa_set_display_orientation(float radians);
void lsa_set_hinge_angle(float radians);           /* a foldable's hinge: 0 closed, pi flat open */
void lsa_set_fold_state(int32_t folded);           /* a foldable: 0 not folded */
void lsa_set_device_mode(uint32_t device_type, int32_t mode); /* audioserver's own, by device type */
void lsa_set_stereo(int32_t on);                   /* stereo (and mono) tracks spatialized */

/* A message from the LSA app (LSA_KEY_PUT, LSA_KEY_DELETE, LSA_KEY_COMMIT): 0, -EAGAIN (the
 * previous message is still being written: send this one again) or -EINVAL. Or one of the
 * framework's own (LSA_KEY_DEVICE_MODE, LSA_KEY_STEREO): 0 or -EINVAL. */
int32_t lsa_set_parameter(uint32_t key, const uint8_t *value, size_t len);

/* LSA_KEY_STATUS or LSA_KEY_GET into out (cap bytes). Returns the full
 * length (more than cap: cut) or -EINVAL. */
int64_t lsa_get_parameter(uint32_t key, const uint8_t *value, size_t len, uint8_t *out, size_t cap);

/* The status text, NUL-terminated (cut at cap), for dumpsys. Returns its
 * full length. */
int64_t lsa_get_status(char *out, size_t cap);

#ifdef __cplusplus
}
#endif

#endif /* LSA_AF_H */
