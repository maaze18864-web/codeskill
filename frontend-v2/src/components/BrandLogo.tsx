import Image from "next/image";

interface BrandLogoProps {
  className?: string;
  alt?: string;
}

export function BrandLogo({
  className = "w-36",
  alt = "Chandigarh University CodeSkill",
}: BrandLogoProps) {
  return (
    <span role="img" aria-label={alt} className={`block max-w-full shrink-0 [container-type:inline-size] ${className}`}>
      <span aria-hidden="true" className="flex items-center justify-between gap-[2cqw]">
        <Image
          src="/cu-logo-tight.png"
          alt=""
          width={548}
          height={200}
          className="h-auto w-[42%] rounded-sm bg-white p-[1.5cqw]"
        />
        <span className="h-[15cqw] w-px shrink-0 bg-border" />
        <Image src="/icon.svg" alt="" width={32} height={32} unoptimized className="h-auto w-[15%]" />
        <span className="whitespace-nowrap text-[8.3cqw] font-bold leading-none tracking-tight text-foreground">
          CodeSkill
        </span>
      </span>
    </span>
  );
}
