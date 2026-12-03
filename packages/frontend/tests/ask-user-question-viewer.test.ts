import { describe, it, expect } from 'vitest';
import { createApp } from 'vue';
import AskUserQuestionViewer from '../src/components/tool-viewers/AskUserQuestionViewer.vue';

const input = { questions: [{ question: 'A?', options: [{ label: 'x' }] }, { question: 'B?', options: [{ label: 'y' }] }] };

function render(output: unknown): string {
  const el = document.createElement('div');
  const app = createApp(AskUserQuestionViewer, { input, output });
  app.mount(el);
  const text = el.textContent ?? '';
  app.unmount();
  return text;
}

describe('AskUserQuestionViewer', () => {
  it('shows an unparsed result once, not per question', () => {
    expect(render('User declined').split('User declined')).toHaveLength(2);
  });

  it('hides the raw result when every question is answered', () => {
    const text = render('Your questions have been answered: "A?"="x", "B?"="typed". You can now continue.');
    expect(text).toContain('Answer: typed');
    expect(text).not.toContain('You can now continue');
  });
});
