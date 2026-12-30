import { ChevronDown, FilePlus2, FlaskConical, KeyRound, RefreshCw, Save, ShieldAlert, Split, Stethoscope, type LucideIcon } from 'lucide-react'
import type { ReactNode } from 'react'
import { GAMES } from '../games'
import { Link, REPO, Title, wrap } from '../kit'

export function Questions() {
  return (
    <section id="questions" className={`${wrap} grid scroll-mt-20 gap-x-16 gap-y-10 pt-32 sm:pt-44 lg:grid-cols-[1fr_1.7fr]`}>
      <Title>Avant de télécharger</Title>
      <div className="border-t border-line">
        <Question Icon={ShieldAlert} q="Windows affiche un avertissement au moment d'installer. C'est normal ?">
          Oui. L'installateur n'est pas signé par un certificat payant, donc Windows ne connaît pas son éditeur. Clique sur « Informations complémentaires », puis « Exécuter quand même ». Le code est public et l'empreinte SHA-256 du fichier est publiée avec chaque version.
        </Question>
        <Question Icon={FlaskConical} q={`Est-ce que les ${GAMES.length} jeux ont été testés ?`}>
          Pour chaque jeu Steam, nous avons installé le vrai chargeur et un vrai mod avec ses dépendances. Le lancement, lui, demande de posséder le jeu : il n'a été essayé qu'avec Schedule I. Si le tien ne démarre pas avec ses mods, <Link href={`${REPO}/issues`}>dis-le sur GitHub</Link>.
        </Question>
        <Question Icon={Stethoscope} q="Un mod fait planter mon jeu. Je fais quoi ?">
          Après la partie, Mz Launcher lit le journal du chargeur et nomme les mods en cause, que tu peux désactiver d'un clic. Tu peux aussi essayer les nouveautés sur une copie de ton environnement, sans toucher à celui qui marche.
        </Question>
        <Question Icon={Split} q="J'utilise déjà Vortex. Est-ce que tout va se mélanger ?">
          Non. Les mods déjà placés dans le dossier du jeu sont ignorés par Mz Launcher, et ceux de Mz Launcher ne sont jamais copiés dans ce dossier.
        </Question>
        <Question Icon={Save} q="Et mes sauvegardes ?">
          Les jeux Steam rangent en général leurs sauvegardes dans un dossier Windows commun : tu les retrouves dans tous tes environnements. Fais-en une copie avant d'essayer un gros mod. Côté Minecraft, chaque environnement a ses propres mondes.
        </Question>
        <Question Icon={FilePlus2} q="Quels fichiers puis-je ajouter à la main ?">
          Des fichiers .zip, .7z, .rar et .dll pour les jeux Steam, .jar et .zip pour Minecraft. Dépose-les dans la fenêtre : utile pour un mod trouvé sur Nexus Mods ou CurseForge. GameBanana, lui, s'installe directement depuis l'application, pour les jeux qui y ont des mods.
        </Question>
        <Question Icon={RefreshCw} q="Comment l'application se met-elle à jour ?">
          Elle cherche une nouvelle version au démarrage, puis toutes les cinq minutes. Quand il y en a une, un clic suffit : l'application se ferme, s'installe et se rouvre.
        </Question>
        <Question Icon={KeyRound} q="Faut-il posséder les jeux ?">
          Oui. Les jeux Steam doivent être installés sur ton PC, et Minecraft Java demande ton compte.
        </Question>
      </div>
    </section>
  )
}

function Question({ Icon, q, children }: { Icon: LucideIcon; q: string; children: ReactNode }) {
  return (
    <details name="questions" className="question group border-b border-line">
      <summary className="flex list-none items-start gap-4 py-5 text-lg font-semibold">
        <Icon aria-hidden="true" className="mt-0.5 size-6 shrink-0 text-soft transition-colors group-open:text-accent" />
        <span className="mr-auto">{q}</span>
        <ChevronDown aria-hidden="true" className="mt-1 size-5 shrink-0 text-soft transition-transform duration-300 group-open:rotate-180" />
      </summary>
      <p className="max-w-[65ch] pb-6 pl-10 text-soft">{children}</p>
    </details>
  )
}
