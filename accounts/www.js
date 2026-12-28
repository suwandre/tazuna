// www.tazuna.fyi: the same address without the www (www.jsonc). Browsers remember it for a day.
export default {
  fetch(request) {
    const { pathname, search } = new URL(request.url);
    return new Response(null, { status: 301, headers: { location: `https://tazuna.fyi${pathname}${search}`, "cache-control": "public, max-age=86400" } });
  },
};
