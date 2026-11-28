import Image from "next/image";
import Link from "next/link";
import { ArrowRight, type LucideIcon } from "lucide-react";

interface PhotoCard {
  title: string;
  description: string;
  href: string;
  photo: string;
  icon: LucideIcon;
}

export function PhotoCards({ cards }: { cards: readonly PhotoCard[] }) {
  return (
    <ul className="grid gap-5 sm:grid-cols-2 lg:auto-rows-fr lg:grid-cols-4">
      {cards.map(({ title, description, href, photo, icon: Icon }) => (
        <li key={title} className="min-w-0">
          <Link
            href={href}
            prefetch={false}
            aria-label={title}
            className="group flex h-full flex-col overflow-hidden rounded-2xl border border-border bg-card transition-[border-color,box-shadow] hover:border-emerald-600 hover:shadow-lg focus-visible:outline-2 focus-visible:outline-offset-4 focus-visible:outline-emerald-600 motion-reduce:transition-none"
          >
            <div className="relative isolate aspect-[8/5] overflow-hidden bg-muted">
              <Image
                src={photo}
                alt=""
                fill
                sizes="(min-width: 1280px) 310px, (min-width: 1024px) 25vw, (min-width: 640px) 50vw, 100vw"
                className="object-cover motion-safe:transition-transform motion-safe:duration-300 motion-safe:group-hover:scale-[1.04]"
              />
              <div className="absolute inset-0 bg-gradient-to-t from-slate-950/85 via-slate-950/25 to-transparent" aria-hidden="true" />
              <div className="absolute inset-x-4 bottom-4 flex items-center justify-between text-white" aria-hidden="true">
                <Icon className="size-6" />
                <span className="flex items-center gap-2 text-sm font-semibold">
                  Explore <ArrowRight className="size-4 motion-safe:transition-transform motion-safe:group-hover:translate-x-1" />
                </span>
              </div>
            </div>
            <div className="space-y-2 p-5">
              <h3 className="text-lg font-semibold leading-tight tracking-tight group-hover:text-emerald-700 dark:group-hover:text-emerald-300">{title}</h3>
              <p className="text-sm leading-relaxed text-muted-foreground">{description}</p>
            </div>
          </Link>
        </li>
      ))}
    </ul>
  );
}
