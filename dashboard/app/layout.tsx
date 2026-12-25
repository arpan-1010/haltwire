import type { Metadata } from "next";
import { Inter } from "next/font/google";
import type { ReactNode } from "react";
import Providers from "./providers";
import "./globals.css";

const inter = Inter({ subsets: ["latin"], display: "swap", variable: "--font-sans" });

export const metadata: Metadata = {
  title: "Haltwire",
  description: "Exploit detection and automatic pausing for DeFi contracts",
  icons: {
    icon: [{ url: "/haltwire-icon.png", type: "image/png", sizes: "64x64" }],
    apple: "/haltwire-mark.png",
    shortcut: "/haltwire-icon.png",
  },
};
export default function RootLayout({ children }: { children: ReactNode }) {
  return (
    <html lang="en" className={inter.variable}>
      <body>
        <Providers>{children}</Providers>
      </body>
    </html>
  );
}