/** Joins class names. Baize lies in the components layer, so a Tailwind class always wins and nothing needs merging. */
export const cn = (...names: (string | false | null | undefined)[]) => names.filter(Boolean).join(' ')
