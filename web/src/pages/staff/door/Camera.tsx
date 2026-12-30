import { useEffect, useEffectEvent, useRef } from 'react'

type Detector = { detect: (from: HTMLVideoElement) => Promise<{ rawValue: string }[]> }
type DetectorClass = { new (options: { formats: string[] }): Detector; getSupportedFormats: () => Promise<string[]> }
/** Gives the text of a QR code in the picture, or nothing. */
type Read = (video: HTMLVideoElement) => Promise<string | undefined>

const WIDEST = 720 // enough for a code on a phone's screen, and quick on an old phone

/** The browser's own reader where there is one. For the others (iPhones, Firefox) one that is plain JavaScript, because our
 *  content policy allows neither WebAssembly nor a file from elsewhere. It is fetched only then. */
async function reader(): Promise<Read> {
  const { BarcodeDetector: Native } = window as { BarcodeDetector?: DetectorClass }
  if (Native && (await Native.getSupportedFormats().catch((): string[] => [])).includes('qr_code')) {
    const detector = new Native({ formats: ['qr_code'] })
    return async (video) => (await detector.detect(video))[0]?.rawValue
  }
  const { decodeQR } = await import('qr/decode.js')
  const canvas = document.createElement('canvas')
  const paper = canvas.getContext('2d', { willReadFrequently: true })
  return async (video) => {
    const scale = Math.min(1, WIDEST / Math.max(video.videoWidth, video.videoHeight))
    canvas.width = Math.round(video.videoWidth * scale)
    canvas.height = Math.round(video.videoHeight * scale)
    paper?.drawImage(video, 0, 0, canvas.width, canvas.height)
    const picture = paper?.getImageData(0, 0, canvas.width, canvas.height)
    try {
      return picture && decodeQR(picture)
    } catch {
      return undefined // no code in this picture: that is how the reader says it
    }
  }
}

const PAUSE = 200
const SAME = 3000

/** The live picture, which reports each code once: the same code counts again only after it was out of view. Pictures
 *  never leave the device and are not kept. */
export function Camera({ onCode, onTrouble }: { onCode: (code: string) => void; onTrouble: (refused: boolean) => void }) {
  const ref = useRef<HTMLVideoElement>(null)
  const code = useEffectEvent(onCode)
  const trouble = useEffectEvent(onTrouble)
  useEffect(() => {
    const video = ref.current!
    let stream: MediaStream | undefined
    let timer: ReturnType<typeof setTimeout> | undefined
    let over = false
    let last = { text: '', at: 0 }
    const look = async (read: Read) => {
      const text = video.videoWidth > 0 ? await read(video).catch(() => undefined) : undefined
      if (over) return
      const now = performance.now()
      if (text) {
        const fresh = text !== last.text || now - last.at > SAME
        last = { text, at: now }
        if (fresh) code(text)
      }
      timer = setTimeout(() => void look(read), PAUSE)
    }
    const start = async () => {
      try {
        stream = await navigator.mediaDevices.getUserMedia({ video: { facingMode: 'environment' }, audio: false })
        const read = await reader()
        if (over) return stop()
        video.srcObject = stream
        await video.play()
        void look(read)
      } catch (error) {
        stop()
        // no camera, no permission, or no internet for the reader: the field below does the same work
        if (!over) trouble(error instanceof DOMException && error.name === 'NotAllowedError')
      }
    }
    const stop = () => stream?.getTracks().forEach((track) => track.stop())
    void start()
    return () => {
      over = true
      clearTimeout(timer)
      stop()
    }
  }, [])
  return <video ref={ref} className="camera" muted playsInline aria-label="Picture of the camera" />
}
