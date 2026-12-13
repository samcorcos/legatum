/** Resend HTTPS email delivery for passwordless sign-in codes. */

export interface SendCodeResult {
  ok: boolean;
  status?: number;
}

export async function sendSignInCodeEmail(params: {
  apiKey: string;
  from: string;
  to: string;
  code: string;
}): Promise<SendCodeResult> {
  const { apiKey, from, to, code } = params;
  const formatted = `${code.slice(0, 3)} ${code.slice(3)}`;
  const text = [
    `Your Legatum sign-in code is: ${formatted}`,
    "",
    "Enter this code in Legatum to sign in and sync your games across devices.",
    "This code expires in 10 minutes. If you did not request it, you can ignore this email.",
  ].join("\n");

  const html = `
    <div style="font-family: -apple-system, BlinkMacSystemFont, 'Segoe UI', sans-serif; color: #1c1917; max-width: 480px; margin: 0 auto; padding: 24px;">
      <p style="font-size: 15px; line-height: 1.5; margin: 0 0 16px;">Your Legatum sign-in code is:</p>
      <p style="font-size: 32px; font-weight: 700; letter-spacing: 0.16em; font-variant-numeric: lining-nums; margin: 0 0 20px; color: #0c0a09;">${formatted}</p>
      <p style="font-size: 14px; line-height: 1.5; color: #57534e; margin: 0 0 8px;">Enter this code in Legatum to sign in and continue your games on another device.</p>
      <p style="font-size: 13px; line-height: 1.5; color: #78716c; margin: 0;">This code expires in 10 minutes. If you did not request it, you can ignore this email.</p>
    </div>
  `.trim();

  const resp = await fetch("https://api.resend.com/emails", {
    method: "POST",
    headers: {
      Authorization: `Bearer ${apiKey}`,
      "Content-Type": "application/json",
    },
    body: JSON.stringify({
      from,
      to: [to],
      subject: `Your Legatum sign-in code: ${formatted}`,
      text,
      html,
    }),
  });
  return { ok: resp.ok, status: resp.status };
}
