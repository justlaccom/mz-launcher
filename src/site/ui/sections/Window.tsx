import { lang, t } from '../i18n'
import { useScroll } from '../motion'
import { wrap } from '../kit'

/** La vraie application, qui se redresse en arrivant à l'écran. */
export function Window() {
  const ref = useScroll<HTMLDivElement>((box, height) => (height - box.top) / (height * 0.75))
  return (
    <section aria-label={t("Aperçu de l'application")} className={`${wrap} pt-10 sm:pt-16`}>
      <div ref={ref} className="window">
        <img src={`/apercu/${lang}.webp`} width={1180} height={740} alt={t('Les mods installés dans un environnement R.E.P.O., avec un interrupteur pour chacun')} className="h-auto w-full rounded-lg border border-line" />
      </div>
    </section>
  )
}
