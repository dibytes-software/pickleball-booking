# Deliberate shortcuts

A shortcut is something simpler than it could be, on purpose. The place in the code says so with a comment that begins with `ponytail:`, and it gets a row here and an issue on GitHub with the label `ponytail-debt`. To see whether this list is still complete: `git grep -n "ponytail:" -- crates web ops`.

There is none at the moment. Those of the first versions were repaired on 2 January 2027.

Two of the repairs need a setting before they do all they can:

| Issue | Without the setting | With it |
|---|---|---|
| [139](https://github.com/Jss-on/pickleball-booking/issues/139) | The app sends "Download everything" itself, and Railway ends that after 15 minutes. After five years of bookings the file has 6.3 GB, which then needs a line of about 65 Mbit/s. | `DOWNLOAD_BUCKET` and its key: the file comes from the storage, and a download that breaks off goes on where it stopped. The speed from Railway to Cloudflare has not been measured. [RUNBOOK](docs/RUNBOOK.md), part 2, C. |
| [141](https://github.com/Jss-on/pickleball-booking/issues/141) | With a Resend key that may only send, an email can still go out twice if every answer of Resend was lost for a whole day. | A key with "Full access": the app asks first whether the email went out. Such a key can also read all emails of the account, so the runbook advises against it. |
