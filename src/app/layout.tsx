import '@/app/global.css';
import { Analytics } from '@vercel/analytics/react';
import { SpeedInsights } from '@vercel/speed-insights/next';
import { GeistMono } from 'geist/font/mono';
import { GeistSans } from 'geist/font/sans';
import type { Metadata } from 'next';
import { headers } from 'next/headers';
import type { JSX, PropsWithChildren } from 'react';

export const generateMetadata = async (): Promise<Metadata> => {
  const readonlyHeaders = await headers();
  return {
    metadataBase: new URL(
      [readonlyHeaders.get('x-forwarded-proto'), readonlyHeaders.get('x-forwarded-host')].join(
        '://',
      ),
    ),
  };
};

export default async function RootLayout({ children }: PropsWithChildren): Promise<JSX.Element> {
  const requestHeaders = await headers();
  const nonce = requestHeaders.get('x-nonce') ?? undefined;
  return (
    <html
      className={`${GeistSans.variable} ${GeistMono.variable}`}
      lang="en-US"
      suppressHydrationWarning
    >
      <head>
        {/* before first paint, so global.css hides the home's blocks only where script will fade them in; backticks, as React escapes quotes in a script's text */}
        <script nonce={nonce}>{'document.documentElement.classList.add(`js`)'}</script>
      </head>
      {/* <body className="bg-[oklch(.1_0_0)]" /> */}
      <body className="bg-[#030303] font-extralight text-white print:bg-white">
        {children}
        <Analytics />
        <SpeedInsights />
      </body>
    </html>
  );
}
