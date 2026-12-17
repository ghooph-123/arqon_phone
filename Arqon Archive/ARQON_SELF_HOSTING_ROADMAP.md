# Arqon Self-Hosting and Native Backend Roadmap

## Non-negotiable project direction

Arqon is intended to become a fully independent language and development platform. The long-term source of truth for language features, public libraries, standard-library behavior, examples, and user-facing APIs is Arqon itself.

Rust source files (`.rs`) are temporary bootstrap implementation details in the current development stage. They are not the intended format for user-authored programs, public library implementations, distributable library source, or the final Arqon developer experience.

The project must not confuse "the current engine is implemented in Rust" with "Arqon depends on Rust as its permanent programming model". These are different stages.

## Target architecture

1. **Arqon language and compiler**
   - Arqon must eventually be able to compile and execute its own implementation.
   - The compiler, parser, runtime services, diagnostics, package tooling, and standard library should progressively move to Arqon source.
   - Self-hosting must be proven with reproducible bootstrap stages: current bootstrap builds the next compiler, and the next compiler rebuilds itself with matching output/behavior.

2. **Arqon libraries**
   - Public libraries such as Graphics, Game, Network, UI, Audio and Storage are authored and distributed as `.arq` source packages.
   - Their public API and reusable high-level behavior must not require consumers to write Rust.
   - A library may use a small host/backend interface for OS, GPU, audio-device, filesystem or networking primitives. That interface is an implementation boundary, not a second public programming language.
   - The same Arqon library source should be usable by supported hosts wherever the underlying capabilities exist.

3. **Platform backends**
   - Native platform integration is inherently platform-specific. Windows window creation, input devices, GPU presentation, audio devices and OS services need a native backend at the bottom.
   - During bootstrap that backend may be implemented in Rust. The long-term goal is to reduce it to a small, stable platform ABI that Arqon libraries call, rather than leaving gameplay, library logic, or public APIs trapped in Rust.
   - A finished Windows game may contain compiled native machine code and runtime components; "everything in Arqon" means the developer authors the game and libraries in Arqon and does not need Rust source or a Rust toolchain. It does not mean an operating system executable can run without any native platform code.

4. **Distribution**
   - End users and game developers should not need to install Rust or see internal `.rs` source files to use Arqon libraries, run a project, or build a distributable game.
   - The final toolchain should package the Arqon program, required `.arq` libraries/assets, and the appropriate compiled runtime/backend into the target application.
   - The Windows game build pipeline must support developer-defined window title, dimensions, icon, and application metadata, then produce a launchable `.exe`.

## Migration rules for ongoing work

- Prefer implementing public APIs and reusable library behavior in `.arq`.
- Do not add a new Rust-only public API when the same interface can reasonably be expressed in Arqon.
- When Rust is required for a bootstrap or platform backend, keep the boundary narrow, document why it exists, and expose it through an Arqon library API.
- Do not claim a library is fully Arqon-native while its essential behavior still exists only in Rust.
- Do not remove current Rust bootstrap code prematurely: first replace it with tested Arqon implementations and verify equivalent behavior on every supported host.
- Every migration step must preserve tests and provide a path to compare the old bootstrap implementation with the new Arqon implementation.

## Game-specific implications

- Game's public API, scene/entity/component authoring, game systems, reusable gameplay helpers and examples are intended to be Arqon-authored.
- Game must remain genre-neutral. The engine supplies generic runtime services; game-specific behavior is authored by developers in Arqon.
- Graphics remains responsible for rendering and window presentation. Game describes scenes and renderable entities and submits render data through a host bridge.
- The Windows host must create a distinct native game window for each launched game, using the title and icon selected by the developer rather than Arqon's Studio icon.
- The future build pipeline must compile an Arqon game into a standalone Windows `.exe` with the runtime/backend packaged or linked appropriately.
- Performance-critical implementation may use optimized native backend code during bootstrap, but the public contract and game logic remain Arqon-authored. Performance decisions must be guided by profiling and representative 3D workloads, not by assuming that a generic runtime is automatically fast enough.

## Current state (December 2026)

- The current parser/interpreter, Game runtime and platform integrations are still substantially implemented in Rust.
- Graphics and Game public wrapper files exist as `.arq`, but parts of their behavior still call host-native functions or emit host protocols.
- The generic Game runtime has scene/entity/system/input/snapshot/collision foundations and renderer-neutral 2D render extraction.
- The generic Game-to-Graphics host adapter, native per-game Windows window lifecycle, standalone game packaging, and Arqon self-hosting compiler are not complete.
- Therefore Arqon is not yet self-hosted, and the current `.rs` files are still required to build the current engine. This is an explicit temporary bootstrap state, not the final architecture.
