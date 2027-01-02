import { readFileSync } from 'node:fs'
import type { RouteObject } from 'react-router'
import { expect, test } from 'vitest'
import { routes } from './routes'

const paths = (list: RouteObject[]): string[] =>
  list.flatMap((route) => [...(route.path && route.path !== '*' ? [route.path] : []), ...paths(route.children ?? [])])
const lines = (file: string) => readFileSync(new URL(file, import.meta.url), 'utf8').trim().split(/\r?\n/)

test('[design-conformance] the app, routes.txt and the Navigation table name the same 19 pages', () => {
  const table = lines('../../DESIGN.md').flatMap((line) => line.match(/^\| `(\/[^`]*)` \|/)?.[1] ?? [])
  expect(table).toHaveLength(19)
  expect(paths(routes).toSorted()).toEqual(table.toSorted())
  expect(lines('../routes.txt')).toEqual(table)
})
