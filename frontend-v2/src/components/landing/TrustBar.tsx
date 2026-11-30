import Link from "next/link";

import { Code2, ShieldCheck, TimerReset, Zap, CircleCheck } from "lucide-react";

const highlights = [
  { icon: ShieldCheck, title: "Secure Code Execution", detail: "Isolated sandbox runtime", href: "/problems" },
  { icon: Zap, title: "Instant Test Evaluation", detail: "Automated test-case feedback", href: "#coding-demo" },
  { icon: Code2, title: "Multiple Languages", detail: "C++, Java, Python, JS, TS, C", href: "#demo-languages" },
  { icon: TimerReset, title: "Real-Time Submissions", detail: "Review your attempts and progress", href: "/dashboard" },
  { icon: CircleCheck, title: "Automated Scoring", detail: "Scores and assessment feedback", href: "/assessments" },
];

export function TrustBar() {
  return (
    <section className="border-b border-emerald-100/70 bg-white/45 px-4 py-8 backdrop-blur-lg dark:border-emerald-950/70 dark:bg-slate-950/40 sm:px-6">
      <nav aria-label="Platform capabilities" className="mx-auto max-w-7xl">
        <ul className="grid auto-rows-fr gap-4 sm:grid-cols-4 md:grid-cols-6 lg:grid-cols-5 xl:gap-5">
          {highlights.map(({ icon: Icon, title, detail, href }) => (
            <li key={title} className="min-w-0 sm:col-span-2 sm:last:col-start-2 md:[&:nth-child(4)]:col-start-2 md:last:col-start-4 lg:col-span-1 lg:[&:nth-child(4)]:col-start-auto lg:last:col-start-auto">
              <Link href={href} prefetch={false} className="block h-full min-h-36 focus-visible:outline-2 focus-visible:outline-offset-2 focus-visible:outline-emerald-600 rounded-lg border border-white/85 bg-white/70 p-5 shadow-sm backdrop-blur-xl dark:border-slate-700/75 dark:bg-slate-900/65">
                <span className="inline-flex h-7 w-7 items-center justify-center rounded-md border border-slate-200 bg-slate-50 text-emerald-700 dark:border-slate-700 dark:bg-slate-800 dark:text-emerald-300"><Icon aria-hidden="true" className="h-4 w-4" /></span>
                <h3 className="mt-2 text-xs font-semibold text-slate-900 dark:text-white">{title}</h3>
                <p className="mt-1 text-xs leading-4 text-slate-500 dark:text-slate-400">{detail}</p>
              </Link>
            </li>
          ))}
        </ul>
      </nav>
    </section>
  );
}

export default TrustBar;
