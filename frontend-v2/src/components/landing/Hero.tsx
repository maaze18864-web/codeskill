"use client";

import Image from "next/image";
import Link from "next/link";
import { ArrowRight } from "lucide-react";
import { useAuth } from "@/context/AuthContext";

export function Hero() {
  const { user, loading } = useAuth();

  return (
    <section className="relative isolate flex min-h-[560px] w-full items-end overflow-hidden border-b border-emerald-100/80 bg-[#0c121c] px-4 pb-16 pt-28 text-white dark:border-emerald-950 sm:px-6 lg:min-h-[640px] lg:items-center lg:pb-20 lg:pt-28">
      <div aria-hidden="true" className="pointer-events-none absolute inset-0 -z-10 lg:left-[8%]">
        <Image
          src="/images/cu-homepage-hero.jpg"
          alt=""
          fill
          preload
          sizes="100vw"
          className="object-cover object-[60%_center] lg:object-center"
        />
        <div className="absolute inset-0 bg-[linear-gradient(180deg,rgba(12,18,28,0.18)_0%,rgba(12,18,28,0.12)_27%,rgba(12,18,28,0.86)_70%,#0c121c_100%)] lg:bg-[linear-gradient(90deg,#0c121c_0%,rgba(12,18,28,0.96)_13%,rgba(12,18,28,0.83)_32%,rgba(12,18,28,0.13)_67%,rgba(12,18,28,0.16)_100%)]" />
      </div>
      <div className="relative mx-auto w-full max-w-7xl">
        <div className="flex flex-col items-start space-y-6 text-left">
          <h1 className="text-[clamp(2.4rem,5.25vw,4rem)] font-semibold leading-[1.02] tracking-[-0.055em] text-white [text-shadow:0_2px_18px_rgb(0_0_0/0.45)]">
            Build Stronger Coding Skills.
          </h1>
          <p className="max-w-lg text-base leading-relaxed text-slate-100 sm:text-lg">
            Practice data structures and algorithms, take proctored assessments, and prepare for technical interviews.
          </p>
          <div className="flex w-full flex-col items-stretch gap-3.5 pt-1 sm:w-auto sm:flex-row sm:items-center">
            {!loading && !user && (
              <Link href="/login" className="group inline-flex h-11 items-center justify-center gap-2 rounded-lg bg-emerald-700 px-6 text-sm font-bold text-white shadow-sm transition hover:scale-[1.02] hover:bg-emerald-800 hover:shadow-md active:scale-[0.98] dark:bg-emerald-500 dark:text-slate-950 dark:hover:bg-emerald-400">
                <span>Log In</span><ArrowRight className="h-4 w-4 transition-transform group-hover:translate-x-0.5" />
              </Link>
            )}
            <Link href="/assessments" className="inline-flex h-11 items-center justify-center gap-2 rounded-lg border border-slate-300 bg-white px-6 text-sm font-semibold text-slate-800 shadow-sm transition hover:border-emerald-300 hover:bg-emerald-50/80 dark:border-slate-700 dark:bg-slate-900/80 dark:text-slate-100 dark:hover:bg-slate-800">
              View Assessments
            </Link>
          </div>
        </div>
      </div>
    </section>
  );
}
