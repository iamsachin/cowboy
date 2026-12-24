import { useTheme } from '../composables/useTheme';

export interface ChartThemeColors {
  grid: string;
  text: string;
  inputBorder: string;
  inputFill: string;
  outputBorder: string;
  outputFill: string;
  projects: string[];
  projectOther: string;
}

export function getChartThemeColors(): ChartThemeColors {
  // Read the theme so computed chart options are rebuilt when it changes
  void useTheme().isDark.value;
  const style = getComputedStyle(document.documentElement);
  const color = (name: string, fallback: string) => style.getPropertyValue(name).trim() || fallback;
  return {
    grid: color('--chart-grid', 'rgba(255, 255, 255, 0.1)'),
    text: color('--chart-text', 'rgba(255, 255, 255, 0.7)'),
    inputBorder: color('--chart-input-border', 'rgba(56, 189, 248, 1)'),
    inputFill: color('--chart-input-fill', 'rgba(56, 189, 248, 0.2)'),
    outputBorder: color('--chart-output-border', 'rgba(192, 132, 252, 1)'),
    outputFill: color('--chart-output-fill', 'rgba(192, 132, 252, 0.2)'),
    projects: [color('--chart-project-1', '#338ced'), color('--chart-project-2', '#e76624'), color('--chart-project-3', '#00a888')],
    projectOther: color('--chart-project-other', '#777777'),
  };
}
