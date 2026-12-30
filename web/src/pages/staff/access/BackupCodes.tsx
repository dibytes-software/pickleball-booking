import { useState } from 'react'
import { useNavigate } from 'react-router'
import { save } from '@/lib/save'
import { Button, CopyButton } from '@/ui/Button'
import { Check } from '@/ui/Field'
import { Card } from '@/ui/pieces'
import { LeaveGuard, useUnsaved } from '../LeaveGuard'
import { Entrance } from './Entrance'

/** Shown once, right after the password was set. Nobody can show them again, so leaving asks first. */
export const BackupCodes = ({ codes }: { codes: string[] }) => (
  <LeaveGuard title="Leave without the codes?" why="These codes are shown only now. Nobody can show them to you again.">
    <Entrance title="Keep your backup codes">
      <Codes codes={codes} />
    </Entrance>
  </LeaveGuard>
)

function Codes({ codes }: { codes: string[] }) {
  const navigate = useNavigate()
  const [kept, setKept] = useState(false)
  useUnsaved(!kept)
  const text = `Backup codes for signing in. Each one works once.\r\n\r\n${codes.join('\r\n')}\r\n`
  return (
    <Card on="cream">
      <p>Your password is saved. When your phone is lost, one of these codes signs you in instead. Each one works once.</p>
      <ol className="figure grid gap-2">
        {codes.map((code) => (
          <li key={code}>{code}</li>
        ))}
      </ol>
      <div className="flex flex-wrap gap-frame">
        <CopyButton value={codes.join('\n')} what="backup codes" />
        <Button onClick={() => save(new Blob([text], { type: 'text/plain' }), 'backup-codes.txt')}>Download</Button>
        <Button onClick={() => print()}>Print</Button>
      </div>
      <Check checked={kept} onChange={(event) => setKept(event.target.checked)}>
        Yes, I keep these codes in a safe place
      </Check>
      <Button look="main-on-paper" wide disabled={!kept} onClick={() => navigate('/staff/sign-in')}>
        Go to sign in
      </Button>
      {!kept && <p className="small">This opens when you have ticked the box. The codes are shown only now.</p>}
    </Card>
  )
}
