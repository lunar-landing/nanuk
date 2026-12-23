<template>
  <svg class="meadow" viewBox="0 0 760 440" preserveAspectRatio="xMidYMid slice" aria-hidden="true">
    <defs>
      <linearGradient id="horizon" x2="0" y2="1">
        <stop stop-color="var(--zenith)"/><stop offset=".75" stop-color="var(--haze)"/>
      </linearGradient>
      <g id="spruce" fill="currentColor">
        <path d="M0 0  -19 39 -10 37 -26 66 -13 63 -31 94 Q0 100 31 94 L13 63 26 66 10 37 19 39Z"/>
        <path d="M-3 93H3V112H-3Z"/>
      </g>
      <g id="grove">
        <use href="#spruce" transform="translate(0 38) scale(.5)"/>
        <use href="#spruce" transform="translate(30 20) scale(.7)"/>
        <use href="#spruce" transform="translate(68 45) scale(.47)"/>
        <use href="#spruce" transform="translate(92) scale(.9)"/>
        <use href="#spruce" transform="translate(135 36) scale(.55)"/>
      </g>
      <g id="daisy">
        <path d="M0 0Q4 14 0 23M1 18L-7 13" stroke="var(--leaf)" stroke-width="3" fill="none" stroke-linecap="round"/>
        <path d="M0 -2C-12 -15 -14 2 -4 2C-14 10 2 14 1 5C9 17 15 1 5 1C16 -8 2 -13 0 -2" fill="#fff9d5"/>
        <circle r="3.5" fill="#f7a531"/>
      </g>
      <path id="shine" d="M0-10Q1-1 8 0Q1 1 0 10Q-1 1-8 0Q-1-1 0-10" fill="#fff"/>
      <path id="cloud" d="M0 0Q8-14 30-14C37-48 88-48 100-21Q126-25 136-7Q149-8 159 0Z"/>
    </defs>
    <path fill="url(#horizon)" d="M0 0H760V440H0Z"/>
    <circle cx="570" cy="105" r="67" fill="#fff7bf" opacity=".22"/>
    <circle cx="570" cy="105" r="46" fill="#fff6c4"/>
    <circle class="moon" cx="588" cy="89" r="40" fill="var(--zenith)"/>
    <g fill="#fffdf0" class="clouds">
      <use href="#cloud" x="70" y="134"/><use href="#cloud" transform="translate(492 145) scale(.65)"/>
      <use href="#cloud" transform="translate(218 87) scale(.42)"/>
    </g>
    <use href="#shine" x="188" y="69"/><use href="#shine" x="485" y="96"/>
    <g class="stars">
      <use href="#shine" x="96" y="126"/><use href="#shine" x="243" y="154"/>
      <use href="#shine" x="410" y="52"/><use href="#shine" x="645" y="136"/>
      <path d="M204 91h1m-86 80h1m153-111h1m-22 60h1m179-45h1m-94-22h1m159 107h1m-33-39h1m167-69h1m25 48h1" stroke="white" stroke-width="3" stroke-linecap="round"/>
    </g>
    <path d="M0 212L108 171Q121 166 140 182L239 239L328 210L407 244L509 190L576 216L671 145Q686 135 700 146L760 182V306H0Z" fill="var(--far)"/>
    <path d="M0 214Q149 182 294 267L438 275Q559 188 760 207V303H0Z" fill="var(--middle)"/>
    <g style="color:var(--middle)">
      <use href="#grove" transform="translate(168 206) scale(.47)"/>
      <use href="#grove" transform="translate(500 208) scale(.38)"/>
    </g>
    <path d="M0 278H760V353H0Z" fill="var(--water)"/>
    <path d="M170 295h62m22 12h54m170-14h63m-35 11h82m-167 10h111" fill="none" stroke="#fff" stroke-width="3" stroke-linecap="round" opacity=".48"/>
    <g style="color:var(--pine)">
      <use href="#grove" transform="translate(-21 130) scale(1.65)"/>
      <use href="#grove" transform="translate(136 233) scale(.63)"/>
      <use href="#grove" transform="translate(780 118) scale(-1.78 1.78)"/>
      <use href="#grove" transform="translate(725 203) scale(-1.06 1.06)"/>
    </g>
    <path fill="var(--bank)" d="M0 249C185 279 116 327 402 332Q567 335 760 262V440H0Z"/>
    <path fill="var(--ground)" d="M0 381Q333 263 760 363V440H0Z"/>
    <ellipse cx="380" cy="353" rx="111" ry="11" fill="#193e35" opacity=".18"/>
    <path fill="var(--leaf)" d="M0 294Q49 267 74 332Q97 302 138 352Q183 338 206 393Q254 376 303 440H0ZM760 310Q728 285 696 347Q645 320 615 382Q576 351 545 413Q513 403 481 440H760Z"/>
    <g fill="none" stroke="var(--bank)" stroke-width="5" stroke-linecap="round">
      <path d="M212 353l-9-10m13 10 4-12m266 34 2-6m6 6 7-8m-190 33-4-6m10 6 4-7m241-57 6-6"/>
    </g>
    <use href="#daisy" x="134" y="364"/><use href="#daisy" transform="translate(166 386) scale(.65)"/>
    <use href="#daisy" x="626" y="394"/><use href="#daisy" transform="translate(657 360) scale(.8)"/>
    <use href="#daisy" transform="translate(536 350) scale(.55)"/>
    <use href="#daisy" transform="translate(239 386) scale(.6)"/>
  </svg>
</template>

<style scoped>
.meadow {
  position:absolute; inset:0; width:100%; height:100%;
  --zenith:#a9dcd8; --haze:#fff4cb; --far:#adcbb6; --middle:#86b59e; --water:#addcd1;
  --pine:#548e76; --bank:#86b470; --ground:#c6dd8b; --leaf:#488468;
}
.clouds { opacity:.84 }
.moon,.stars { opacity:0 }
.night .meadow {
  --zenith:#243459; --haze:#bc98a9; --far:#726f92; --middle:#555a7c; --water:#777fa3;
  --pine:#303d63; --bank:#445c70; --ground:#688a82; --leaf:#243758;
}
.night .clouds { opacity:.12 }
.night .moon,.night .stars { opacity:1 }
</style>
