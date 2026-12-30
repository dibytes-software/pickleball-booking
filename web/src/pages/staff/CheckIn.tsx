import { useEffect, useEffectEvent, useRef, useState } from 'react'
import { useLocation, useNavigate } from 'react-router'
import type { CheckInRequest, DoorAnswer } from '@/lib/api'
import { useSend } from '@/lib/send'
import { Button } from '@/ui/Button'
import { Field } from '@/ui/Field'
import { Card } from '@/ui/pieces'
import { Warning } from '@/ui/states'
import { Answer } from './door/Answer'
import { Camera } from './door/Camera'
import { StaffPage } from './Layout'

type Camera = 'on' | 'off' | 'refused' | 'missing'
const WHY: Partial<Record<Camera, string>> = {
  refused: 'The browser may not use the camera. Allow it in the settings of this page, or type the code.',
  missing: 'There is no camera to use here. Type the code.',
}

export default function CheckIn() {
  const navigate = useNavigate()
  // the desk's scan field sends a code along; it stays out of the address and works only once
  const sent = (useLocation().state as { code?: string } | null)?.code
  const field = useRef<HTMLFormElement>(null)
  const [camera, setCamera] = useState<Camera>(sent ? 'off' : 'on')
  const [said, setSaid] = useState<DoorAnswer>()
  const [wrong, setWrong] = useState<string>()
  const send = useSend<DoorAnswer>({ onSuccess: setSaid })
  const code = (send.variables?.body as CheckInRequest | undefined)?.code ?? ''

  const ask = (body: CheckInRequest) => {
    setSaid(undefined)
    setWrong(undefined)
    send.mutate({ path: '/api/staff/check-in', body })
  }
  const arrive = useEffectEvent(() => {
    if (!sent) return
    void navigate('.', { replace: true, state: null })
    send.mutate({ path: '/api/staff/check-in', body: { code: sent } satisfies CheckInRequest })
  })
  useEffect(() => arrive(), [])

  const input = () => field.current?.querySelector('input')
  const close = () => {
    setSaid(undefined)
    send.reset()
    input()?.focus()
  }
  // a second code must not push away the question about a card, or an answer that is on its way
  const scan = (text: string) => {
    if (!send.isPending && said?.answer !== 'card') ask({ code: text })
  }

  return (
    <StaffPage title="Check-in">
      <h1 className="heading">Check-in</h1>
      <div className="door">
        <div role="status" className="answer">
          {send.isPending && <Card on="navy">Looking for the booking</Card>}
          {said && <Answer said={said} code={code} onDone={setSaid} onSeen={() => ask({ code, card_seen: true })} onClose={close} />}
          {!said && !send.isPending && !send.error && !WHY[camera] && <p>Hold the QR code in front of the camera, or type the booking code.</p>}
        </div>
        {send.error && (
          <Card on="navy">
            <Warning>{send.error.message}</Warning>
            <Button onClick={() => ask(send.variables!.body as CheckInRequest)}>Try the same code again</Button>
          </Card>
        )}
        <Card className="scanner">
          {camera === 'on' ? (
            <Camera
              onCode={scan}
              onTrouble={(refused) => {
                setCamera(refused ? 'refused' : 'missing')
                input()?.focus()
              }}
            />
          ) : (
            <>
              {WHY[camera] && <p role="status">{WHY[camera]}</p>}
              <Button onClick={() => setCamera('on')}>{camera === 'off' ? 'Use the camera' : 'Try the camera again'}</Button>
            </>
          )}
          <form
            ref={field}
            className="typed-code"
            noValidate
            onSubmit={(event) => {
              event.preventDefault()
              const typed = String(new FormData(event.currentTarget).get('code')).trim()
              if (!typed) return setWrong('Type the booking code. It has 6 letters and digits.')
              event.currentTarget.reset() // ready for the next scan of a handheld reader
              ask({ code: typed })
            }}
          >
            <Field label="Booking code" name="code" autoComplete="off" autoCapitalize="characters" spellCheck={false} placeholder="KT7-42Q" error={wrong} />
            <Button type="submit" look={said?.answer === 'card' ? 'quiet' : 'main'}>
              Check in
            </Button>
          </form>
        </Card>
      </div>
    </StaffPage>
  )
}
