// What a player's page sends. The race (node) and the load (k6) both use it, so nothing here may need either of them.

/** The load goes against our own program only: this computer, or a host that the person who starts it types twice. */
export function ownAddress(address, named) {
  const host = /^https?:\/\/([\w.-]+)(:\d+)?$/.exec(address ?? '')?.[1];
  if (!host) throw new Error(`"${address}" is not an address such as http://localhost:8080`);
  if (host !== 'localhost' && host !== '127.0.0.1' && host !== named)
    throw new Error(`refused: ${host} is not this computer. If it is our own test copy, type its host again as the second word`);
  return address;
}

const some = Math.floor(Math.random() * 1e8); // so that a second run is about other people

/** One of up to 16 million players, each with an own internet connection. Railway replaces that header with the real one. */
export const headers = (address, player) => ({
  'content-type': 'application/json',
  origin: address,
  'x-real-ip': `10.${(player >> 16) & 255}.${(player >> 8) & 255}.${player & 255}`,
});

export const wish = (player, court_id, hours) => ({
  court_id,
  hours,
  name: 'Ana Load',
  email: `load-${some + player}@example.com`,
  mobile: `09${String(some + player).padStart(9, '0')}`,
});

/** Every free court of every free hour in the answer of /api/days/{day}. */
export const freeOf = (view) => view.hours.flatMap((h) => h.free_courts.map((court) => ({ day: view.day, starts_at: h.starts_at, court })));

export const dayAfter = (day, days) => new Date(Date.parse(day) + days * 864e5).toISOString().slice(0, 10);
