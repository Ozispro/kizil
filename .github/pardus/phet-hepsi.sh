#!/bin/bash
# SPDX-License-Identifier: GPL-3.0-only
# Copyright (C) 2026 Ozispro
# PhET'in bütün simülasyonlarını tek tek açar: hangi motorda, kaç saniyede, hangi hatayla. PARCA/PARCALAR: listeyi böler. LISTE: yalnız bunlar
# dene.sh gibi çalışır: phet-hepsi.sh PAKET.deb ÇIKTI_KLASÖRÜ
source <(sed '/^T0=/,$d' "$(dirname "$0")/dene.sh")
[ -n "$E" ] || { say "dokunmatik ekran kurulamadı"; exit 1; }
as /usr/bin/kizil >/dev/null 2>&1 & sleep 9; stop
eval "$(declare -f as | sed 's/KIZIL_GUNLUK=1/KIZIL_GUNLUK=${G:-1}/')"
engine() { pgrep -f WebKitWebProcess >/dev/null && echo WebKit || echo KızılFire; }
images() { for f in "$O"/*.png; do echo "RESIM $(basename "$f" .png) $(convert "$f" -resize 480x -quality 45 jpg:- | base64 -w0)"; done; }

L="acid-base-solutions alpha-decay area-builder area-model-algebra area-model-decimals area-model-introduction area-model-multiplication arithmetic
atomic-interactions balancing-act balancing-chemical-equations balloons-and-static-electricity bending-light beta-decay blackbody-spectrum build-a-fraction
build-a-molecule build-a-nucleus build-an-atom buoyancy buoyancy-basics calculus-grapher capacitor-lab-basics center-and-variability charges-and-fields
circuit-construction-kit-ac circuit-construction-kit-ac-virtual-lab circuit-construction-kit-dc circuit-construction-kit-dc-virtual-lab collision-lab
color-vision concentration coulombs-law curve-fitting density diffusion energy-forms-and-changes energy-skate-park energy-skate-park-basics
equality-explorer equality-explorer-basics equality-explorer-two-variables expression-exchange faradays-electromagnetic-lab faradays-law
forces-and-motion-basics fourier-making-waves fraction-matcher fractions-equality fractions-intro fractions-mixed-numbers friction function-builder
function-builder-basics gas-properties gases-intro gene-expression-essentials generator geometric-optics geometric-optics-basics graphing-lines
graphing-quadratics graphing-slope-intercept gravity-and-orbits gravity-force-lab gravity-force-lab-basics greenhouse-effect hookes-law
isotopes-and-atomic-mass john-travoltage keplers-laws least-squares-regression magnet-and-compass magnets-and-electromagnets make-a-ten
masses-and-springs masses-and-springs-basics mean-share-and-balance membrane-transport models-of-the-hydrogen-atom molarity molecule-polarity
molecule-shapes molecule-shapes-basics molecules-and-light my-solar-system natural-selection neuron normal-modes number-compare number-line-distance
number-line-integers number-line-operations number-pairs number-play ohms-law pendulum-lab ph-scale ph-scale-basics photoelectric-effect plinko-probability
projectile-data-lab projectile-motion projectile-sampling-distributions proportion-playground quadrilateral quantum-coin-toss quantum-measurement ratio-and-proportion
reactants-products-and-leftovers resistance-in-a-wire rutherford-scattering sound-waves states-of-matter states-of-matter-basics trig-tour
under-pressure unit-rates vector-addition vector-addition-equations wave-interference wave-on-a-string waves-intro"
[ -n "${LISTE:-}" ] && L=$LISTE && PARCALAR=1
n=0
for a in $L; do
  n=$((n + 1)); [ $((n % ${PARCALAR:-1})) = "${PARCA:-0}" ] || continue
  : >"$O/kizil.txt"; T1=$(date +%s); G=1; case $a in area-builder|area-model-decimals) G=2;; esac
  W=0 run "https://phet.colorado.edu/sims/html/$a/latest/${a}_all.html?locale=tr"
  # Açılış ekranında (logo) az renk vardır
  c=0; while :; do shot $a; c=$(colors $a); s=$(($(date +%s) - T1)); [ "$c" -ge 300 ] || [ $s -ge 45 ] && break; sleep 1; done
  sleep 2; w=$(engine); shot $a
  # İlk ekranın simgesi (2-4 ekranlı simülasyonlarda); tek ekranlılarda ortaya dokunuş
  t d 770 540; sleep 4; shot $a-2; d=$(diffpx $a $a-2)
  say "$a: $([ "$c" -ge 300 ] && echo açıldı || echo AÇILMADI) ($s sn), $w, '$(name)', renk $c $(colors $a-2), dokunma $d, bellek $(mem)"
  grep -aE "^(betik|modül|yakalanmayan|motor değişiyor)" -A5 "$O/kizil.txt" | sed 's|https://phet.colorado.edu/sims/html/||g' | cut -c1-420 | head -16
  grep -a "konsol: tanı" "$O/kizil.txt" | cut -c9-900
  [ $G = 2 ] && [ -n "${ISKELET:-}" ] && { n0=$(grep -an "^iskelet" "$O/kizil.txt" | tail -1 | cut -d: -f1); tail -n +${n0:-1} "$O/kizil.txt" | grep -a "^isk" | cut -c1-600 | head -95; }
  stop
done
echo "--- sonuç"; cat "$O/sonuc.txt"
images
