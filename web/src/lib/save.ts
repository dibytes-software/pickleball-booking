/** Puts a picture or a PDF on the device: a picture on a phone through its own share sheet, where "Save image" leads to
 *  the photos; everything else as a download. Has to follow a press directly, so load the content before. */
export async function save(content: Blob, name: string) {
  const file = new File([content], name, { type: content.type })
  const onPhone = matchMedia('(pointer: coarse)').matches && content.type.startsWith('image/')
  if (onPhone && navigator.canShare?.({ files: [file] })) {
    try {
      await navigator.share({ files: [file] })
      return
    } catch (error) {
      if (error instanceof DOMException && error.name === 'AbortError') return // closed without saving
    }
  }
  const link = document.createElement('a')
  link.href = URL.createObjectURL(file)
  link.download = name
  link.click()
  setTimeout(() => URL.revokeObjectURL(link.href), 60_000)
}
