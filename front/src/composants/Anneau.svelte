<script lang="ts">
  import { etatDe } from "../lib/format";
  let { score, etat }: { score: number | null; etat: string | null } = $props();
  const TOUR = 150.8;
  const valeur = $derived(score ?? 0);
</script>

<div class="score">
  <svg viewBox="0 0 58 58" width="58" height="58" aria-hidden="true">
    <circle class="score-track" cx="29" cy="29" r="24" fill="none" stroke-width="5"></circle>
    <circle class="score-arc" cx="29" cy="29" r="24" fill="none" stroke-width="5" stroke-linecap={valeur ? "round" : "butt"} stroke-dasharray={TOUR}
      style:stroke={etatDe(etat).couleur} style:stroke-dashoffset={(TOUR * (1 - valeur / 100)).toFixed(1)}></circle>
  </svg>
  <div class="score-num" aria-hidden="true" style:--n={valeur}></div>
  <span class="sr">Score {valeur} sur 100</span>
</div>
