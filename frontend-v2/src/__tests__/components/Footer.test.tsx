import React from 'react';
import '@testing-library/jest-dom';
import { render, screen } from '@testing-library/react';
import { Footer } from '@/components/Footer';

// Mock Next.js routing
jest.mock('next/navigation', () => ({
  usePathname: jest.fn(),
}));
import { usePathname } from 'next/navigation';

describe('Footer Component', () => {
  it.each(['/', '/contests', '/assessments', '/problems', '/privacy'])(
    'shows the same compact footer on %s',
    (pathname) => {
      jest.mocked(usePathname).mockReturnValue(pathname);
      render(<Footer />);

      expect(screen.getByRole('img', { name: 'CodeSkill by Chandigarh University' })).toBeInTheDocument();
      expect(screen.getByRole('navigation', { name: 'Footer' })).toBeInTheDocument();
      expect(screen.getByRole('link', { name: 'Privacy Policy' })).toHaveAttribute('href', '/privacy');
      expect(screen.queryByText('Proctored & Verified Examination Infrastructure')).not.toBeInTheDocument();
    },
  );

  it('hides the footer on workspace/editor pages', () => {
    jest.mocked(usePathname).mockReturnValue('/problems/two-sum');

    const { container } = render(<Footer />);

    // It should render null (nothing)
    expect(container.firstChild).toBeNull();
  });
});

it('hides the footer on the contest attempt workspace', () => {
  jest.mocked(usePathname).mockReturnValue('/contests/contest-id/attempt');
  const { container } = render(<Footer />);
  expect(container.firstChild).toBeNull();
});
