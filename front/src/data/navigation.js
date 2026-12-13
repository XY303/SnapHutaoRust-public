export const NAV_GROUPS = [
  {
    id: 'common',
    title: null,
    items: [
      { id: 'home', path: '/', label: '主页', icon: '/assets/navigation/Announcement.png' },
      { id: 'feedback', path: '/feedback', label: '反馈中心', icon: '/assets/navigation/Feedback.png', wip: true },
    ],
  },
  {
    id: 'tools',
    title: '工具',
    items: [
      { id: 'launch-game', path: '/launch-game', label: '启动游戏', icon: '/assets/navigation/LaunchGame.png' },
      { id: 'gacha-log', path: '/gacha-log', label: '祈愿记录', icon: '/assets/navigation/GachaLog.png' },
      { id: 'daily-note', path: '/daily-note', label: '实时便笺', icon: '/assets/navigation/DailyNote.png' },
      { id: 'avatar-property', path: '/avatar-property', label: '我的角色', icon: '/assets/navigation/AvatarProperty.png', wip: true },
    ],
  },
  {
    id: 'wiki',
    title: '资料',
    items: [
      {
        id: 'komaniya',
        label: '狛荷屋',
        icon: '/assets/navigation/Backpack.png',
        externalUrl: 'https://www.bilibili.com/toy/Komaniya',
        externalTitle: '更好的原神·狛荷屋',
        windowLabel: 'komaniya-webview',
      },
      { id: 'wiki-avatar', path: '/wiki-avatar', label: '角色图鉴', icon: '/assets/navigation/WikiAvatar.png', wip: true },
      { id: 'wiki-weapon', path: '/wiki-weapon', label: '武器图鉴', icon: '/assets/navigation/WikiWeapon.png', wip: true },
      { id: 'wiki-monster', path: '/wiki-monster', label: '怪物图鉴', icon: '/assets/navigation/WikiMonster.png', wip: true },
    ],
  },
];
