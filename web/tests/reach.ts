import { expect, type Page } from '@playwright/test'

/** Presses Tab until something with this name has the focus, or with words that fit. Whatever has the focus on the way has
 *  to show it. Shift+Tab goes back. */
export async function reach(page: Page, name: string | RegExp, key: 'Tab' | 'Shift+Tab' = 'Tab') {
  for (let press = 0; press < 60; press++) {
    await page.keyboard.press(key)
    // on the calendar button inside a date field only :focus-within finds the field, and the button's ring is the browser's own
    const { text, visible } = await page.locator(':focus, input:focus-within').evaluate((element) => {
      const label = (element as HTMLInputElement).labels?.[0]
      const shown = label && element.matches('.sr-only') ? label : element
      return {
        text: (element.getAttribute('aria-label') ?? label?.textContent ?? element.textContent ?? '').trim(),
        visible: !element.matches(':focus') || getComputedStyle(shown).outlineStyle !== 'none',
      }
    }, undefined, { timeout: 5000 })
    expect(visible, `the focus on "${text}" can be seen`).toBe(true)
    if (typeof name === 'string' ? text === name : name.test(text)) return
  }
  throw new Error(`${key} does not reach "${name}"`)
}

/** Goes there and presses Enter. */
export async function enter(page: Page, name: string | RegExp, key?: 'Tab' | 'Shift+Tab') {
  await reach(page, name, key)
  await expect(page.locator(':focus')).toBeEnabled() // a payment that has just opened cannot be approved for a second
  await page.keyboard.press('Enter')
}
