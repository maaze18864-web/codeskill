import { BrandLogo } from "@/components/BrandLogo";
import type { ComponentType } from 'react';
import Link from 'next/link';
import { GraduationCap } from 'lucide-react';

export interface FooterLink {
  title: string;
  href: string;
  icon?: ComponentType<{ className?: string }>;
}

export interface FooterSection {
  label: string;
  links: FooterLink[];
}

export interface FooterSectionProps {
  sections?: FooterSection[];
  brandName?: string;
  tagline?: string;
  className?: string;
}

// Clean Social SVG components
const LinkedInIcon = ({ className = "size-4" }: { className?: string }) => (
  <svg className={className} fill="currentColor" viewBox="0 0 24 24">
    <path d="M19 3a2 2 0 0 1 2 2v14a2 2 0 0 1-2 2H5a2 2 0 0 1-2-2V5a2 2 0 0 1 2-2h14m-.5 15.5v-5.3a3.26 3.26 0 0 0-3.26-3.26c-.85 0-1.84.52-2.28 1.3v-1.11h-2.79v8.37h2.79v-4.93c0-.77.62-1.4 1.39-1.4a1.4 1.4 0 0 1 1.4 1.4v4.93h2.75M6.46 10.9v8.37H9.2V10.9H6.46M7.83 6.64a1.53 1.53 0 1 0 0 3.06 1.53 1.53 0 0 0 0-3.06Z" />
  </svg>
);

const YouTubeIcon = ({ className = "size-4" }: { className?: string }) => (
  <svg className={className} fill="currentColor" viewBox="0 0 24 24">
    <path d="m10 15 5.19-3L10 9v6m11.56-7.83c.13.47.22 1.1.28 1.9.07.8.1 1.49.1 2.09L22 12c0 2.19-.16 3.8-.44 4.83-.25.9-.83 1.48-1.73 1.73-.47.13-1.33.22-2.65.28-1.3.07-2.49.1-3.59.1L12 19c-4.19 0-6.8-.16-7.83-.44-.9-.25-1.48-.83-1.73-1.73-.13-.47-.22-1.1-.28-1.9-.07-.8-.1-1.49-.1-2.09L2 12c0-2.19.16-3.8.44-4.83.25-.9.83-1.48 1.73-1.73.47-.13 1.33-.22 2.65-.28 1.3-.07 2.49-.1 3.59-.1L12 5c4.19 0 6.8.16 7.83.44.9.25 1.48.83 1.73 1.73Z" />
  </svg>
);

const InstagramIcon = ({ className = "size-4" }: { className?: string }) => (
  <svg className={className} fill="currentColor" viewBox="0 0 24 24">
    <path d="M12 2.163c3.204 0 3.584.012 4.85.07 3.252.148 4.771 1.691 4.919 4.919.058 1.265.069 1.645.069 4.849 0 3.205-.012 3.584-.069 4.849-.149 3.225-1.664 4.771-4.919 4.919-1.266.058-1.644.07-4.85.07-3.204 0-3.584-.012-4.849-.07-3.26-.149-4.771-1.699-4.919-4.92-.058-1.265-.07-1.644-.07-4.849 0-3.204.013-3.583.07-4.849.149-3.227 1.664-4.771 4.919-4.919 1.266-.057 1.645-.069 4.849-.069zm0-2.163c-3.259 0-3.667.014-4.947.072-4.358.2-6.78 2.618-6.98 6.98-.059 1.281-.073 1.689-.073 4.948 0 3.259.014 3.668.072 4.948.2 4.358 2.618 6.78 6.98 6.98 1.281.058 1.689.072 4.948.072 3.259 0 3.668-.014 4.948-.072 4.354-.2 6.782-2.618 6.979-6.98.059-1.28.073-1.689.073-4.948 0-3.259-.014-3.667-.072-4.947-.196-4.354-2.617-6.78-6.979-6.98-1.281-.059-1.69-.073-4.949-.073zm0 5.838a6.162 6.162 0 1 0 0 12.324 6.162 6.162 0 0 0 0-12.324zM12 16a4 4 0 1 1 0-8 4 4 0 0 1 0 8zm6.406-11.845a1.44 1.44 0 1 0 0 2.881 1.44 1.44 0 0 0 0-2.881z" />
  </svg>
);

const FacebookIcon = ({ className = "size-4" }: { className?: string }) => (
  <svg className={className} fill="currentColor" viewBox="0 0 24 24">
    <path d="M24 12.073c0-6.627-5.373-12-12-12s-12 5.373-12 12c0 5.99 4.388 10.954 10.125 11.854v-8.385H7.078v-3.47h3.047V9.43c0-3.007 1.792-4.669 4.533-4.669 1.312 0 2.686.235 2.686.235v2.953H15.83c-1.491 0-1.956.925-1.956 1.874v2.25h3.328l-.532 3.47h-2.796v8.385C19.612 23.027 24 18.062 24 12.073z" />
  </svg>
);

const defaultFooterLinks: FooterSection[] = [
  {
    label: 'Platform',
    links: [
      { title: 'Assessments', href: '/assessments' },
      { title: 'Coding Problems', href: '/problems' },
      { title: 'Campus Leaderboard', href: '/leaderboard' },
      { title: 'Student Dashboard', href: '/dashboard' },
    ],
  },
  {
    label: 'Preparation & Tracks',
    links: [
      { title: 'Data Structures & Algorithms', href: '/problems' },
      { title: 'Dynamic Programming', href: '/problems' },
      { title: 'Interview Evaluation', href: '/assessments' },
      { title: 'Campus Contests', href: '/contests' },
    ],
  },
  {
    label: 'Institutional & Legal',
    links: [
      { title: 'Skill Development', href: '/skill-development' },
      { title: 'Help & Contact', href: '/contact' },
      { title: 'Privacy Policy', href: '/privacy' },
      { title: 'Terms of Examination', href: '/terms' },
      { title: 'Faculty / Controller Login', href: '/admin/login' },
    ],
  },
  {
    label: 'Connect & Community',
    links: [
      { title: 'LinkedIn', href: 'https://www.linkedin.com/school/chandigarh-university/', icon: LinkedInIcon },
      { title: 'YouTube', href: 'https://www.youtube.com/user/chandigarhuniversity', icon: YouTubeIcon },
      { title: 'Instagram', href: 'https://www.instagram.com/chandigarhuniversity/', icon: InstagramIcon },
      { title: 'Facebook', href: 'https://www.facebook.com/chandigarhuniversitygharuan', icon: FacebookIcon },
    ],
  },
];

export function FooterSectionView({
  sections = defaultFooterLinks,
  brandName = 'CodeSkill',
  tagline = 'Standardized examination portal and algorithmic skill-building platform engineered for developers, students, and technical evaluations.',
  className = '',
}: FooterSectionProps) {
  const linkClass = "relative inline-flex min-h-8 items-center gap-2 rounded-sm text-sm leading-snug text-muted-foreground hover:text-foreground focus-visible:text-foreground focus-visible:outline-2 focus-visible:outline-offset-4 focus-visible:outline-primary after:absolute after:inset-x-0 after:bottom-0 after:h-px after:origin-left after:scale-x-0 after:bg-linear-to-r after:from-indigo-500 after:to-pink-500 after:content-[''] hover:after:scale-x-100 focus-visible:after:scale-x-100 motion-safe:transition-[color,transform] motion-safe:duration-300 motion-safe:after:transition-transform motion-safe:after:duration-300 motion-safe:hover:translate-x-1.5 lg:text-base";

  return (
    <footer className={`rounded-t-[2.5rem] border border-b-0 border-border bg-background px-5 pb-10 pt-10 text-foreground sm:px-6 lg:px-[5vw] lg:pt-[4.5rem] ${className}`}>
      <div className="mx-auto w-full">
        <div className="grid items-start gap-8 xl:grid-cols-[minmax(0,2.25fr)_minmax(0,4fr)] xl:gap-9">
          <div className="min-w-0 space-y-4 lg:space-y-5">
            <Link href="/" className="inline-flex max-w-full rounded-md focus-visible:outline-2 focus-visible:outline-offset-4 focus-visible:outline-primary">
              <BrandLogo alt={`${brandName} by Chandigarh University`} className="w-56 sm:w-[17rem]" />
            </Link>
            <p className="flex items-center gap-2 text-sm font-semibold leading-snug text-emerald-700 dark:text-emerald-300 lg:text-base">
              <GraduationCap aria-hidden="true" className="size-5 shrink-0" /> Department of Skill Development
            </p>
            <p className="max-w-[30rem] text-sm leading-relaxed text-muted-foreground lg:text-[1.05rem]">{tagline}</p>
          </div>

          <nav aria-label="Footer" className="grid min-w-0 grid-cols-2 items-start gap-x-5 gap-y-8 md:grid-cols-4 md:gap-x-6 xl:gap-x-7">
            {sections.map((section) => (
              <div key={section.label} className="min-w-0">
                <h3 className="mb-3 text-sm font-extrabold uppercase leading-snug tracking-[0.06em] lg:mb-6">{section.label}</h3>
                <ul className="grid gap-1.5 lg:gap-2">
                  {section.links.map((link) => (
                    <li key={link.title}>
                      {link.href.startsWith('http') ? (
                        <a href={link.href} target="_blank" rel="noopener noreferrer" className={linkClass}>
                          {link.icon && <link.icon className="size-4 shrink-0" />}
                          {link.title}
                        </a>
                      ) : (
                        <Link href={link.href} prefetch={false} className={linkClass}>
                          {link.icon && <link.icon className="size-4 shrink-0" />}
                          {link.title}
                        </Link>
                      )}
                    </li>
                  ))}
                </ul>
              </div>
            ))}
          </nav>
        </div>

        <p className="mt-10 border-t border-border pt-6 lg:mt-12 text-center text-xs leading-relaxed text-muted-foreground">
          © {new Date().getFullYear()} <span className="font-semibold text-foreground">{brandName}</span>{" · "}
          Department of Skill Development &amp; Lab, Chandigarh University. All rights reserved.
        </p>
      </div>
    </footer>
  );
}

export default FooterSectionView;
