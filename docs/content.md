# Content and compatibility

## Current authoring paths

| Change | Coupled definitions | Check |
| --- | --- | --- |
| Good | Append to [GOODS](../src/market.rs), make the container in [cargo.py](../tools/cargo.py), append to [CASES](../src/scene.rs) | Historical hold and paid slots, model and market |
| World | Append to [World](../src/galaxy.rs) and [planet.wesl](../assets/shaders/planet.wesl), select variants through World::grown | Existing systems retain locations, trade and order |
| Station | Harbour, [stations.py](../tools/stations.py), generated solids | Cradle and approach lane remain clear |
| Ship | [build_models.py](../tools/build_models.py), scene handles, play and flight | Nose points along Blender +Y and Bevy −Z, engines and muzzles align |
| Speech | Approved words in [make_voice.py](../tools/make_voice.py), both recordings and [voice.rs](../src/voice.rs) | Keep the on-screen line and verify both voices |

Use the [project instructions](../AGENTS.md) to regenerate models, sounds and page assets. Never hand-edit generated files.

## Accepted design

Keep definitions in typed Rust catalogues. Separate ship geometry, handling, equipment and mount positions from ownership, faction and skill. Use typed IDs for goods, systems, jobs, careers and discoveries. Persist stable symbols for new content. Keep explicit legacy slot and shader mappings. Version galaxy generation if an intentional change breaks reference seeds. Display label changes must preserve identity.

Group balance values that designers tune together. Preserve algorithm-specific constants locally. Check unique IDs and complete asset mappings. Public mods, fleets and new exploration gameplay fall outside stabilization.

### Economy and law

Separate criminal debt from private bounties and current local hostility. Lawful raider kills can attract a hunter without making the pilot an outlaw. Defeating a hunter clears the associated private writ. Payment, surrender and qualifying releases affect criminal debt. Existing writs follow [migration rules](persistence.md).

Keep sale, purchase, possession, confiscation and release permissions independent of stock. A guarded buyer need not resell a crate. Track origin where it changes legality, costs or job ownership. Report partial bulk trades with the accepted count and reason. Indivisible transactions succeed in full or leave state unchanged.
