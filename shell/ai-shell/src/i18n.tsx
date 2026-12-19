import React, { createContext, useCallback, useContext, useEffect, useState } from 'react';

export type UiLanguage = 'tr' | 'en';

const STORAGE_KEY = 'aether_ui_lang';

interface I18nContextValue {
  lang: UiLanguage;
  setLang: (next: UiLanguage) => void;
  /** Inline bilingual selector: t('Türkçe metin', 'English text') */
  t: (tr: string, en: string) => string;
  locale: string;
}

const I18nContext = createContext<I18nContextValue>({
  lang: 'tr',
  setLang: () => undefined,
  t: (tr) => tr,
  locale: 'tr-TR',
});

function detectInitialLang(): UiLanguage {
  try {
    const saved = window.localStorage.getItem(STORAGE_KEY);
    if (saved === 'en' || saved === 'tr') return saved;
  } catch {
    // ignore storage errors
  }
  return 'tr';
}

export const I18nProvider: React.FC<{ children: React.ReactNode }> = ({ children }) => {
  const [lang, setLangState] = useState<UiLanguage>(detectInitialLang);

  const setLang = useCallback((next: UiLanguage) => {
    setLangState(next);
    try {
      window.localStorage.setItem(STORAGE_KEY, next);
    } catch {
      // ignore
    }
    if (typeof document !== 'undefined') {
      document.documentElement.lang = next;
    }
  }, []);

  useEffect(() => {
    if (typeof document !== 'undefined') {
      document.documentElement.lang = lang;
    }
  }, [lang]);

  const t = useCallback((tr: string, en: string) => (lang === 'en' ? en : tr), [lang]);
  const locale = lang === 'en' ? 'en-US' : 'tr-TR';

  return (
    <I18nContext.Provider value={{ lang, setLang, t, locale }}>
      {children}
    </I18nContext.Provider>
  );
};

export function useI18n(): I18nContextValue {
  return useContext(I18nContext);
}
