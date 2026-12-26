// the stand-in for eve's `@/server/esi` (see war-hooks.mjs): the three feeds the faction-warfare service reads, from what the generator set
export const getFwSystems = async () => globalThis.__war.systems;
export const getFwStats = async () => globalThis.__war.stats;
export const getFactions = async () => globalThis.__war.factions;
