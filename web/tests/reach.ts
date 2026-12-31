import { expect, type Page } from '@playwright/test'

/** Presses Tab until something with this name has the focus, or with words that fit. Whatever has the focus on the way has
 *  to show it. */
export async function reach(page: Page, name: string | RegExp) {
  for (let press = 0; press < 60; press++) {
    await page.keyboard.press('Tab')
    const { text, visible } = await page.locator(':focus').evaluate((element) => {
      const label = (element as HTMLInputElement).labels?.[0]
      const shown = label && element.matches('.sr-only') ? label : element
      return {
        text: (element.getAttribute('aria-label') ?? label?.textContent ?? element.textContent ?? '').trim(),
        visible: getComputedStyle(shown).outlineStyle !== 'none',
      }
    })
    expect(visible, `the focus on "${text}" can be seen`).toBe(true)
    if (typeof name === 'string' ? text === name : name.test(text)) return
  }
  throw new Error(`Tab does not reach "${name}"`)
}
