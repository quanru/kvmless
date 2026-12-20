#include <AudioUnit/AudioUnit.h>
#include <stdatomic.h>
#include <stdio.h>
#include <string.h>
#include <unistd.h>
#include <errno.h>

enum { RATE = 48000, TARGET = 48 * 35, LIMIT = 48 * 75, CAPACITY = 16384 };
static _Atomic unsigned frames[CAPACITY];
static _Atomic unsigned long long written, consumed;
static unsigned peak, skips, underruns;
static int primed;

// Only the audio thread advances the read position. Never block Core Audio.
static OSStatus render(void *context, AudioUnitRenderActionFlags *flags,
                       const AudioTimeStamp *time, UInt32 bus, UInt32 count,
                       AudioBufferList *buffers) {
    (void)context; (void)flags; (void)time; (void)bus;
    unsigned *out = buffers->mBuffers[0].mData;
    unsigned long long end = atomic_load(&written);
    unsigned long long start = atomic_load(&consumed);
    if (end - start > LIMIT) {
        start = end - TARGET;
        skips++;
    }
    unsigned available = (unsigned)(end - start);
    if (available > peak) peak = available;
    if (available >= TARGET) primed = 1;
    unsigned take = primed ? (available < count ? available : count) : 0;
    for (unsigned i = 0; i < take; i++)
        out[i] = atomic_load_explicit(&frames[(start + i) % CAPACITY], memory_order_relaxed);
    if (take < count) {
        memset(out + take, 0, (count - take) * sizeof(*out));
        if (primed) underruns++;
        primed = 0;
    }
    atomic_store(&consumed, start + take);
    return noErr;
}

static void check(OSStatus status) {
    if (status) {
        fprintf(stderr, "Core Audio error %d\n", (int)status);
        exit(1);
    }
}

int main(int argc, char **argv) {
    int probe = argc == 2 && !strcmp(argv[1], "--probe");
    AudioComponentDescription desc = {
        .componentType = kAudioUnitType_Output,
        .componentSubType = kAudioUnitSubType_DefaultOutput,
        .componentManufacturer = kAudioUnitManufacturer_Apple
    };
    AudioComponent component = AudioComponentFindNext(NULL, &desc);
    if (!component) return 1;
    AudioUnit unit;
    check(AudioComponentInstanceNew(component, &unit));
    AudioStreamBasicDescription format = {
        .mSampleRate = RATE, .mFormatID = kAudioFormatLinearPCM,
        .mFormatFlags = kAudioFormatFlagIsSignedInteger | kAudioFormatFlagIsPacked,
        .mBytesPerPacket = 4, .mFramesPerPacket = 1, .mBytesPerFrame = 4,
        .mChannelsPerFrame = 2, .mBitsPerChannel = 16
    };
    check(AudioUnitSetProperty(unit, kAudioUnitProperty_StreamFormat,
          kAudioUnitScope_Input, 0, &format, sizeof(format)));
    AURenderCallbackStruct callback = {render, NULL};
    check(AudioUnitSetProperty(unit, kAudioUnitProperty_SetRenderCallback,
          kAudioUnitScope_Input, 0, &callback, sizeof(callback)));
    check(AudioUnitInitialize(unit));
    check(AudioOutputUnitStart(unit));
    if (!probe) {
        puts("ready");
        fflush(stdout);
    }
    unsigned block[480];
    size_t used = 0;
    unsigned long long pos = 0;
    for (;;) {
        ssize_t n = read(STDIN_FILENO, (char *)block + used, sizeof(block) - used);
        if (n < 0 && errno == EINTR) continue;
        if (n <= 0) break;
        used += n;
        if (used < sizeof(block)) continue;
        used = 0;
        for (unsigned i = 0; i < 480; i++)
            atomic_store_explicit(&frames[pos++ % CAPACITY], block[i], memory_order_relaxed);
        atomic_store(&written, pos);
    }
    AudioOutputUnitStop(unit);
    if (probe)
        printf("peak_ms=%.1f remaining_ms=%.1f skips=%u underruns=%u rendered=%llu\n",
               peak / 48.0, (pos - atomic_load(&consumed)) / 48.0,
               skips, underruns, atomic_load(&consumed));
    AudioComponentInstanceDispose(unit);
    return 0;
}
