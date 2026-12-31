# Content and compatibility

## Where identity lives

Apex compiles the catalogues into the game. Keep display text separate from the values used by saves, generators and shaders. A label can change without moving a single crate. See [the decision](decisions/004-content-identifiers.md) and [checkpoint rules](persistence.md).

| Content | Identity | Compatibility rule |
| --- | --- | --- |
| Goods | [GoodId](../src/market.rs) | The symbol identifies the good. The explicit slot indexes the legacy hold, total paid and station shifts. Each good names its own container. |
| Systems | [Generation and SystemId](../src/galaxy.rs) | The generator, seed and system number identify a destination. Jobs, jumps and shifts use typed destinations. |
| Jobs | [JobId](../src/work.rs) | The numeric ID follows a job from offer through acceptance, flight and settlement. Names and titles are presentation. |
| Careers | [CareerId](../src/profiles.rs) | The directory uses the fixed-width hexadecimal ID. Renaming a pilot leaves the directory alone. |
| Discoveries | [DiscoveryId](../src/folk.rs) | Preserve the three legacy knowledge slots and the seeded selection order. |
| Worlds | [World::shader](../src/galaxy.rs) | Each explicit number matches a named constant in [planet.wesl](../assets/shaders/planet.wesl). |
| Stations | [Harbour::file](../src/galaxy.rs) | The model stem also keys the collision catalogue. All stations share the approach lane and cradle. |
| Ships | [ShipId](../src/ships.rs) | The saved symbol selects a design. The design names its model independently of the pilot’s role. |

Use symbolic IDs for new persisted content. Keep old numbers reserved when retiring content. Preserve fixed inputs to procedural rolls, including trade columns and good slots. Add an explicit generation variant and keep the original generator if changing reference systems intentionally.

## Change a catalogue

**Goods.** Append a distinct `GoodId` and row in `GOODS`. Use the next unused slot. Put its generator in [cargo.py](../tools/cargo.py) and reference its stem from the row. Preserve all [historical goods](../tests/fixtures/goods.json). Test older hold lengths in the [decoder](../src/career/disk.rs) before extending a saved array. Both quantities and paid totals need migration.

**Worlds and stations.** Give a new world a fresh code, update `World::ALL`, add matching height and surface cases and use `World::grown` for compatible variants. Check [reference systems and routes](../tests/fixtures/galaxies.json). A [station generator](../tools/stations.py) produces the model and solids together. Verify the lane with [collision tests](../src/solid.rs).

**Ships.** A [design](../src/ships.rs) groups handling, hull, collision radius, shield, weapon timing, skill scaling, muzzles, exhaust, plating and preview size. Match the geometry in [build_models.py](../tools/build_models.py). Forward is +Y in Blender and −Z in Bevy. Add the ID to the design list and keep the index test green. [Side::design](../src/folk.rs) supplies the usual choice for a role. A stock pilot can fly a different design. Only the Saltwing can be owned in this release.

**Speech.** Keep approved text in [make_voice.py](../tools/make_voice.py), the line and timing in [voice.rs](../src/voice.rs) and both recordings in the corresponding voice directories. Keep the written cue on screen. The [sound tests](../src/sound.rs) decode every line.

Run [the local checks](testing.md) after changes. Follow the [regeneration instructions](../AGENTS.md) to update shipped files deliberately. Public mods, fleets and new exploration gameplay fall outside stabilization.

## Who can collect

[Writs](../src/career/writs.rs) records three balances. The amounts below are credits.

| Balance | Source | Effect | Cleared by |
| --- | --- | --- | --- |
| Criminal | Attacks on lawful ships and stations, unpaid bills for dents, robbery, evasion, witnessed dumping, rejected bribes and unpaid fines | Patrol interest and outlaw threshold | Payment, surrender or voluntary release |
| Private | 25 per raider the pilot destroys | Hunter threshold | Defeating the hunter who carries the writ |
| Legacy | The old `price` from an earlier checkpoint | Both thresholds | Either route, once |

[Outlaw status](../src/career/writs.rs) starts at 2,000 due to the wardens. It affects arrival, raider allegiance and eligibility for raider rewards. [Local hostility](../src/law.rs) lasts one visit. A fifth stray hit, an aimed shot or a fifth bolt into the station can turn a patrol hostile well below the threshold. Stations count bolts and dents apart from hits on ships, also for one visit. [Hunters](../src/play/encounters.rs) may arrive from 400 in combined private and legacy claims. A hunter carries the amount offered on arrival. A later kill adds 25 to the next writ.

Station payment requires the entire amount due. Surrender means a search, then payment as far as the purse allows. A voluntary release earns 120 and reduces debt by up to 500 per person. All three settle the legacy balance first. See [historical saves](persistence.md).

## Market and patrol rules

[Counter::quote](../src/market.rs) separates a station’s bid, ask and public stock. An absent price means no trade in that direction. An ask with zero stock means sold out. Each quote looks up the station shift once. A delivery still lowers later bids where the counter cannot resell it. Smugglers use the underlying local price independently of the public counter.

| Cargo | Station sells below order | Station buys | Search |
| --- | ---: | --- | --- |
| Ordinary goods | All systems | Everywhere | Leave aboard |
| Unstamped crates | 0.75 | Everywhere | Confiscate and fine 350 each |
| Hushdust | 0.55 | Everywhere | Confiscate and fine 450 each |
| Stolen lances | 0.55 | Everywhere | Confiscate and fine 800 each |
| Captives | 0.20 | Below 0.20 | Fine 2,000 per purchase and take rescued people home free |

[Cargo rules](../src/career/cargo.rs) keep one total cost per good. Purchases increase the paid total. Salvage adds no cost. For captives, sales draw from purchased units first, using their average cost and leaving the remainder for the last unit. Patrol suspicion, bribes and fines exclude rescues. No patrol starts a search below order 0.20. Dumping never removes people. Stations at or above 0.20 allow release.

[Orders](../src/career/station.rs) reprice each crate. A failed single purchase leaves the career unchanged. A partial bulk purchase returns the requested and accepted counts and the first refusal. The interface awards one trade deed per crate and saves the completed portion once.
