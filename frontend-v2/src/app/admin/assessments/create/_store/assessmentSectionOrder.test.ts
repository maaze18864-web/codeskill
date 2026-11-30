import { defaultSectionTitle, useAssessmentStore } from './useAssessmentStore';

describe('assessment section order', () => {
  beforeEach(() => useAssessmentStore.getState().reset());

  it.each([0, 1])('renumbers default labels after deleting index %i', (removedIndex) => {
    const { addSection, removeSection, updateSection } = useAssessmentStore.getState();
    addSection();
    addSection();
    const before = useAssessmentStore.getState().sections;
    expect(new Set(before.map(section => section.id)).size).toBe(3);
    updateSection(before[2].id, { description: 'Keep these instructions' });

    removeSection(before[removedIndex].id);

    const after = useAssessmentStore.getState().sections;
    expect(after.map(section => section.title)).toEqual(['Section A', 'Section B']);
    expect(after.map(section => section.order)).toEqual([0, 1]);
    expect(after.map(section => section.id)).toEqual(
      before.filter((_, index) => index !== removedIndex).map(section => section.id),
    );
    expect(after[1].description).toBe('Keep these instructions');
  });

  it('keeps custom titles while closing the order gap', () => {
    const { addSection, removeSection, updateSection } = useAssessmentStore.getState();
    addSection();
    const [first, second] = useAssessmentStore.getState().sections;
    updateSection(second.id, { title: 'Coding' });

    removeSection(first.id);
    addSection();

    expect(useAssessmentStore.getState().sections.map(({ title, order }) => ({ title, order }))).toEqual([
      { title: 'Coding', order: 0 },
      { title: 'Section B', order: 1 },
    ]);
    expect(defaultSectionTitle(26)).toBe('Section AA');
  });
});
