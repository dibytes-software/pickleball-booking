import type { Page } from '@playwright/test'
import { encodeQR } from 'qr'

/** A recorded picture stands in for the camera: this QR code, a little askew as on a phone that somebody holds up, or
 *  only white paper when there is no text. */
export const showToCamera = (page: Page, text: string) =>
  page.addInitScript(
    (rows) => {
      navigator.mediaDevices.getUserMedia = () => {
        const canvas = document.createElement('canvas')
        canvas.width = 960
        canvas.height = 720
        const paper = canvas.getContext('2d')!
        const draw = () => {
          paper.setTransform(1, 0, 0, 1, 0, 0)
          paper.fillStyle = '#777'
          paper.fillRect(0, 0, 960, 720)
          paper.translate(480, 360)
          paper.rotate(0.06)
          paper.fillStyle = '#fff'
          paper.fillRect(-200, -200, 400, 400)
          paper.fillStyle = '#000'
          const side = 336 / rows.length
          rows.forEach((row, y) => row.forEach((dark, x) => dark && paper.fillRect(-168 + x * side, -168 + y * side, side + 0.5, side + 0.5)))
        }
        draw()
        setInterval(draw, 100) // a stream only moves on when its canvas is drawn again
        return Promise.resolve(canvas.captureStream(10))
      }
    },
    text ? encodeQR(text, 'raw', { ecc: 'medium', border: 1 }) : [],
  )

/** NotAllowedError: the person or the browser said no. NotFoundError: there is none. */
export const noCamera = (page: Page, name: 'NotAllowedError' | 'NotFoundError') =>
  page.addInitScript((why) => {
    navigator.mediaDevices.getUserMedia = () => Promise.reject(new DOMException('', why))
  }, name)
