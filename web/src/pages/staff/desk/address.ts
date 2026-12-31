import { useSearchParams } from 'react-router'

/** What is open on a page of the counter stands in the address, so that a reload and the way back keep it. Never what
 *  somebody typed: names and mobile numbers would stay in the browser's list of visited pages. That goes into `state`. */
export type Open = { payment?: string; day?: string; panel?: string; block?: string; entry?: string }

/** Closes the panel. */
export const SHUT: Open = { panel: undefined, block: undefined, entry: undefined }

const changed = (before: URLSearchParams, changes: Open) => {
  const all: Open = { ...Object.fromEntries(before), ...changes }
  return new URLSearchParams(Object.entries(all).filter(([, value]) => value))
}

export function useAddress() {
  const [params, setParams] = useSearchParams()
  return {
    asked: Object.fromEntries(params) as Open,
    /** For a link: <Link to={at({ payment: id })} preventScrollReset>. */
    at: (changes: Open) => ({ search: `?${changed(params, changes)}` }),
    go: (changes: Open, state?: unknown) => setParams((before) => changed(before, changes), { replace: true, preventScrollReset: true, state }),
  }
}
