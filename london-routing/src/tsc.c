#include <stdint.h>

#if defined(__x86_64__)
#include <x86intrin.h>
#include <emmintrin.h>

__attribute__((visibility("hidden")))
uint64_t blood_rdtsc_ordered(void) {
    _mm_lfence();
    uint64_t t = __rdtsc();
    _mm_lfence();
    return t;
}

__attribute__((visibility("hidden")))
void blood_record_event_nt(uint64_t *buf, uint64_t idx, uint64_t hi) {
    uint64_t val = hi | (uint64_t)(uint32_t)__rdtsc();
    _mm_stream_si64((long long *)(buf + idx), (long long)val);
}

__attribute__((visibility("hidden")))
void blood_sfence(void) {
    _mm_sfence();
}
#else
#include <time.h>

__attribute__((visibility("hidden")))
uint64_t blood_rdtsc_ordered(void) {
    struct timespec ts;
    if (clock_gettime(CLOCK_MONOTONIC, &ts) != 0) {
        return 0;
    }
    return (uint64_t)ts.tv_sec * 1000000000ULL + (uint64_t)ts.tv_nsec;
}

__attribute__((visibility("hidden")))
void blood_record_event_nt(uint64_t *buf, uint64_t idx, uint64_t hi) {
    buf[idx] = hi | (uint64_t)(uint32_t)blood_rdtsc_ordered();
}

__attribute__((visibility("hidden")))
void blood_sfence(void) {}
#endif
