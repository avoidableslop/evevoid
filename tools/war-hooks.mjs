// Loader hooks for tools/gen-war.mjs: eve's faction-warfare service imports its ESI client (a network) and `server-only` (a marker that
// throws outside the bundler). Here the first is a stand-in that answers with the board the generator sets, and the second is empty. The
// service itself, and the baked universe it looks systems up in, are eve's own.

export async function resolve(specifier, context, next) {
  if (specifier === "server-only") return { url: "data:text/javascript,", shortCircuit: true };
  if (specifier === "@/server/esi") return { url: new URL("./war-esi.mjs", import.meta.url).href, shortCircuit: true };
  return next(specifier, context);
}
