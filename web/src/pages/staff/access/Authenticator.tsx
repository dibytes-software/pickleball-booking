import { useQuery } from '@tanstack/react-query'
import { useEffect, useId, useRef } from 'react'
import type { LinkInfo } from '@/lib/api'
import { file } from '@/lib/http'
import { Button, CopyButton } from '@/ui/Button'

/** Connects the owner's authenticator app: scan the picture, open it on this phone, or type the key. */
export function Authenticator({ as, app: { uri, key } }: { as: string; app: NonNullable<LinkInfo['authenticator']> }) {
  const id = useId() // not the link: secrets do not belong into the name of a question
  const picture = useQuery({ queryKey: ['authenticator', id], queryFn: () => file('/api/staff/link/qr.png', { as }), staleTime: Infinity, gcTime: 0 })
  const image = useRef<HTMLImageElement>(null)
  useEffect(() => {
    if (!picture.data || !image.current) return
    const url = URL.createObjectURL(picture.data)
    image.current.src = url
    return () => URL.revokeObjectURL(url)
  }, [picture.data])
  return (
    <>
      <p>Scan this with an app such as Google Authenticator. From then on it shows a new code every 30 seconds.</p>
      {picture.isError ? (
        <p className="small">The picture did not load. Type the key below into the app instead.</p>
      ) : (
        <img ref={image} className="qr justify-self-center" width={232} height={232} alt="QR code for your authenticator app" />
      )}
      <Button asChild className="wide">
        <a href={uri}>The app is on this phone</a>
      </Button>
      <div className="copy">
        <div>
          <span className="label">Or type this key</span>
          <span className="figure">{key.match(/.{1,4}/g)?.join(' ')}</span>
        </div>
        <CopyButton value={key} what="key" />
      </div>
    </>
  )
}
