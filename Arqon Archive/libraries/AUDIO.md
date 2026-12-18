# Arqon Audio 0.1.0

Arqon Audio is an experimental browser-only library for short sound effects and looping music. Load it with `lib audio`.

## API

| Function | Purpose |
|---|---|
| `audio_unlock()` | Show the browser's explicit sound-enable control. |
| `audio_preload(url)` | Ask the browser to preload an audio resource. |
| `audio_play(id, url, volume)` | Play a one-shot sound on a named voice. |
| `audio_play_loop(id, url, volume)` | Play a looping sound on a named voice. |
| `audio_music(url, volume)` | Start looping music, replacing the previous music track. |
| `audio_stop(id)` | Stop a named sound voice. |
| `audio_stop_music()` | Stop the music track. |
| `audio_set_volume(id, volume)` | Set a voice volume. |
| `audio_set_music_volume(volume)` | Set music volume. |
| `audio_stop_all()` | Stop all sound voices and music. |
| `audio_clear_cache()` | Stop playback and release preloaded audio elements. |

Volumes are clamped to 0.0–1.0 by the browser host. Reusing a voice ID replaces its previous sound.

## Browser autoplay policy

Browsers may reject playback until the user interacts with the page. Audio commands are still accepted, but blocked playback is held pending and the editor shows a **Включить звук** button. The user must click that button; this is intentional and cannot be bypassed by Arqon code.

The button attempts all pending sounds directly in the click handler so the browser receives a valid user gesture. If the browser still rejects playback, the sound remains pending and the button is shown again.

## Resource limits and URLs

- At most 16 active sound voices.
- At most 16 preloaded audio URLs.
- Audio URLs must be HTTP(S), relative/same-origin web paths, or small embedded WAV data URLs.
- Embedded WAV data URLs are limited to 8 KiB.
- Audio is played through browser `HTMLAudioElement` instances. The browser manages decoding and network caching.
- `audio_clear_cache()` stops all playback and releases the host's preloaded elements. It does not erase the browser's HTTP cache.

This library currently targets the web host only. Native Desktop audio output, spatial audio, audio mixing buses, streaming controls, and a cross-platform engine audio backend are not implemented.

## Example

Run `audio_example.arq`. It preloads a short embedded WAV tone, requests audio unlock, and plays a confirmation sound. If autoplay is blocked, click **Включить звук** in the toolbar.
