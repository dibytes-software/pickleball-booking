import { useState } from 'react'
import { z } from 'zod'
import type { AccountRequest, PaymentAccount } from '@/lib/api'
import { between } from '@/lib/fields'
import { accountName, METHODS } from '@/lib/format'
import { Check, Field } from '@/ui/Field'
import { Mark } from '@/ui/pieces'
import { CancelButton, Lines } from './Lines'
import { PartForm } from './PartForm'
import { pictureId, PictureField } from './PictureField'
import type { PartProps } from './settings'

const ONLINE = ['gcash', 'maya', 'bank'] as const
const NUMBER = 'Type the account number, 4 to 40 letters, digits, spaces and dashes.'
const ACCOUNT = z.object({
  method: z.enum(ONLINE),
  /** Only there when the account is with a bank. */
  bank_name: between(2, 80, 'Type the name of the bank, 2 to 80 characters.').optional(),
  account_name: between(2, 80, 'Type the name on the account, 2 to 80 characters.'),
  account_number: between(4, 40, NUMBER).regex(/^[a-z\d +-]*$/i, NUMBER),
  qr_picture_id: pictureId,
  active: z.string().optional().transform(Boolean),
})

type Account = PaymentAccount & { active: boolean }

/** Where players send their money. Each change needs the second step and is emailed to every owner. */
export const Accounts = ({ settings, next, done }: PartProps) => (
  <>
    <p>Players pay to these accounts. Every owner gets an email when one of them changes.</p>
    <Lines
      items={settings.accounts}
      nameOf={(account) => `${accountName(account)} ${account.account_number}`}
      renderLine={(account) => (
        <>
          <b>{accountName(account)}</b> {!account.active && <Mark>Switched off</Mark>}
          <span className="block">{account.account_name}</span>
          <span className="block">{account.account_number}</span>
        </>
      )}
      add="Add an account"
      renderForm={(account, close) => <AccountForm account={account} close={close} />}
      next={done ? next : undefined}
    />
  </>
)

function AccountForm({ account, close }: { account?: Account; close: (said?: string) => void }) {
  const [method, setMethod] = useState(account?.method ?? 'gcash')
  return (
    <PartForm
      schema={ACCOUNT}
      request={({ bank_name, active, ...typed }) => ({
        path: account ? `/api/staff/settings/accounts/${account.id}` : '/api/staff/settings/accounts',
        method: account ? 'PUT' : 'POST',
        body: { ...typed, bank_name: bank_name ?? null, active: account ? active : true } satisfies AccountRequest,
      })}
      save={account ? 'Save account' : 'Add account'}
      onSaved={() => close(account ? 'The account is saved.' : 'The account is added.')}
      beside={<CancelButton close={close} />}
    >
      {(errors, touch) => (
        <>
          <Field as="select" label="Kind of account" name="method" value={method} onChange={(event) => setMethod(event.target.value as Account['method'])} error={errors.method}>
            {ONLINE.map((one) => (
              <option key={one} value={one}>
                {METHODS[one]}
              </option>
            ))}
          </Field>
          {method === 'bank' && <Field label="Name of the bank" name="bank_name" defaultValue={account?.bank_name ?? ''} error={errors.bank_name} />}
          <Field label="Name on the account" name="account_name" autoComplete="off" defaultValue={account?.account_name} error={errors.account_name} />
          <Field label="Account number" name="account_number" autoComplete="off" defaultValue={account?.account_number} error={errors.account_number} hint="Players see it and copy it, so check each digit." />
          <PictureField
            label={account?.qr_picture_id ? 'Choose another QR picture' : 'Add the QR picture'}
            name="qr_picture_id"
            use="account"
            saved={account?.qr_picture_id ?? null}
            alt="QR code of this account"
            error={errors.qr_picture_id}
            touch={touch}
          />
          {account && (
            <Check name="active" defaultChecked={account.active}>
              Players can pay to this account
            </Check>
          )}
        </>
      )}
    </PartForm>
  )
}
