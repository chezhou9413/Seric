//本地短对话只保留当前话题和本轮比分，输入不会离开页面。
const choices = {
  pat: ['摸摸头', 'Head pat'], wink: ['眨个眼', 'Wink'], play: ['猜拳', 'Play a round'],
  case: ['推荐案例', 'Pick a demo'], outfit: ['看换装', 'Costumes'], start: ['怎么入门', 'Get started'],
  download: ['下载编辑器', 'Download'], rock: ['石头', 'Rock'], scissors: ['剪刀', 'Scissors'],
  paper: ['布', 'Paper'], again: ['再来一局', 'Again'], talk: ['聊点别的', 'Let’s chat'],
  novice: ['第一次做', 'First time'], rigged: ['已经绑好骨骼', 'Already rigged'],
  knot: ['发饰', 'Hairpin'], leap: ['看动作', 'Action'], koi: ['看蒙皮', 'Mesh'],
  ok: ['挺好的', 'Pretty good'], tired: ['有点累', 'A bit tired'],
};
const home = ['pat', 'play', 'case'];
const moves = ['rock', 'scissors', 'paper'];

//按关键词识别自然输入，按钮与文字都进入相同的应答流程。
function intent(value, last) {
  const line = value.trim().toLowerCase().replace(/[。！!，,？?~～.]+$/g, '');
  //短答沿用上一句的问题，单独输入“好”也可以接着聊。
  if (/^(好[的呀啊吧]?|行|可以[啊呀]?|嗯+|想|是[的啊]?|当然|来吧|yes|ok(ay)?|sure|please)$/.test(line)) {
    return ({ welcome: 'pat', pat: 'pat', coat: 'outfit', ok: 'play', round: 'again',
      talk: 'ok', start: 'novice', praise: 'knot', tired: 'pat' })[last] || 'talk';
  }
  if (/^(不[要想用啦了]?|算了|不了|no|nope|stop)$/.test(line)) return 'rest';
  if (/^(还有呢|然后呢|下一个|换一个|next|what else|more)$/.test(line)) {
    return ({ novice: 'stride', case: 'outfit', outfit: 'leap', leap: 'stride',
      stride: 'koi', koi: 'case', start: 'novice', play: 'talk' })[last] || 'case';
  }
  if (/新手|第一次|没做过|没绑|beginner|first time/.test(line)) return 'novice';
  if (/绑好|绑完|有骨骼|already rigged/.test(line)) return 'rigged';
  if (/怎么做.*眨眼|眨眼.*(怎么|制作)|how.*blink/.test(line)) return 'blinkHelp';
  if (/^(你呢|你今天怎么样|how about you|and you|how are you)$/.test(line)) return 'day';
  const match = Object.entries(choices).find(([, words]) => words.some(word => word.toLowerCase() === line));
  if (match) return match[0];
  if (/^(我出|出|i (pick|choose) )?(石头|拳头|rock)$/.test(line)) return 'rock';
  if (/^(我出|出|i (pick|choose) )?(剪子|剪刀|scissors?)$/.test(line)) return 'scissors';
  if (/^(我出|出|i (pick|choose) )?(布|包袱|paper)$/.test(line)) return 'paper';
  if (/再来|再玩|again/.test(line)) return last === 'pat' || last === 'wink' ? last : 'again';
  if (/猜拳|玩|游戏|无聊|bored|game|play|rps/.test(line)) return 'play';
  if (/摸|揉|拍拍|head ?pat|pet you/.test(line)) return 'pat';
  if (/戳|脸|cheek|poke/.test(line)) return 'left';
  if (/眨|眼睛|跟随|wink|blink|eyes/.test(line)) return 'wink';
  if (/发饰|发簪|燕子|丝带|hair|swallow|ribbon/.test(line)) return 'knot';
  if (/下载|安装|价格|多少钱|收费|免费|download|install|price|cost\b|free/.test(line)) return 'download';
  if (/换装|衣服|皮肤|天线|外壳|outfit|costume|antenna|shell|skins?\b/.test(line)) return 'outfit';
  if (/跑步|走路|行走|walk|run\b/.test(line)) return 'stride';
  if (/跳|挥斩|战斗|招式|leap|slash/.test(line)) return 'leap';
  if (/网格|蒙皮|风向袋|mesh|windsock|skinning|koi/.test(line)) return 'koi';
  if (/案例|示例|演示|模板|立绘|demo|example|template/.test(line)) return 'case';
  if (/新手|教程|入门|怎么|骨骼|编辑器|丝线|seric|begin|editor|help|start/.test(line)) return 'start';
  if (/心情不好|累|烦|困|难过|不开心|伤心|难受|焦虑|tired|sad|bad day/.test(line)) return 'tired';
  if (/开心|高兴|很好|快乐|great|happy/.test(line)) return 'ok';
  if (/漂亮|好看|可爱|美|喜欢你|夸|beautiful|lovely|cute|pretty|love/.test(line)) return 'praise';
  if (/谢谢|感谢|thank/.test(line)) return 'thanks';
  if (/再见|拜拜|晚安|bye|good night/.test(line)) return 'bye';
  if (/你是谁|名字|是谁|做什么|who are you|name/.test(line)) return 'who';
  if (/你好|您好|哈[啰喽]|嗨|早|下午好|晚上好|聊天|在吗|\b(hello|hey|hi|morning)\b/.test(line)) return 'talk';
  return 'unknown';
}

//把回复、表情和下一轮可选动作一起交给立绘。
export function initDialogue(getLang, react, signal) {
  const form = document.getElementById('conversation');
  const input = document.getElementById('chat-input');
  const prompt = document.getElementById('chat-line');
  const reply = document.getElementById('reply');
  const options = document.getElementById('chat-choices');
  const score = [0, 0];
  let pats = 0, last = '', round = null;
  //每次显示时按当前界面语言选择短句。
  const pick = (zh, en) => getLang() === 'zh' ? zh : en;

  //按当前语言生成短句，切换语言时不重新出拳。
  function respond(key) {
    //快捷选项与台词一起更新。
    const line = (zh, en, mood = 'talk', next = home, link = '') => ({ text: pick(zh, en), mood, next, link });
    switch (key) {
      case 'rest': return line('好，那就一起吹会儿风吧。', 'All right. Let’s enjoy the breeze.', 'soft', ['talk', 'case']);
      case 'day': return line('刚学会单眼眨眼，给你看看！', 'I’ve been practicing my wink. How’s this?', 'left', ['wink', 'pat', 'play']);
      case 'blinkHelp': return line('先画一张闭眼表情，再在时间轴上切换眼睛的贴图。', 'Draw a closed eye, then swap the eye attachment on the timeline.', 'right', ['start', 'case'], '#editor/portrait');
      case 'welcome': return line('你好呀，试着摸摸我的头发？', 'Hi there! Try patting my head.');
      case 'talk': return line('嗨，你今天过得怎么样？', 'Hey! How’s your day going?', 'left', ['ok', 'tired', 'play']);
      case 'ok': return line('那正好，来一局猜拳吧！', 'Nice! Up for rock, paper, scissors?', 'happy', ['play', 'case']);
      case 'tired': return line('先歇一会儿吧。我陪你看看天上的云。', 'Take a breather. We can watch the clouds for a bit.', 'soft', ['pat', 'play']);
      case 'pat': return pats % 3 === 1
        ? line('嗯……再摸一下嘛。', 'Mmm… one more pat?', 'happy', ['pat', 'knot', 'play'])
        : pats % 3 === 2 ? line('好舒服，差点睡着了。', 'That feels nice. I nearly dozed off.', 'soft')
          : line('头发都揉乱啦，帮我理一下？', 'My hair’s all tousled! Help me fix it?', 'right', ['knot', 'play']);
      case 'left': case 'right': return line('哎呀，这边有点痒！', 'Hey, that tickles!', key, ['wink', 'pat', 'play']);
      case 'wink': return line('看这里！换个方向试试，我能跟上。', 'Over here! Move your pointer. I can follow.', 'right');
      case 'knot': return line('这只金燕子衔着的，是一根红丝线。', 'See the golden swallow? It’s holding a red thread.', 'left');
      case 'coat': return line('喜欢这件外套？想看看换装动画吗？', 'Like my jacket? Want to see a costume change?', 'surprise', ['outfit', 'case']);
      case 'praise': return line('谢谢！我今天特意挑了这支发簪。', 'Thanks! I picked this hairpin just for today.', 'happy', ['knot', 'play', 'case']);
      case 'thanks': return line('不客气，还有什么想试的？', 'Anytime! What else should we try?', 'happy');
      case 'bye': return line('下次来，再陪我玩一局吧。', 'See you next time. I’ll want a rematch!', 'left');
      case 'who': return line('我在丝线官网当向导，也喜欢陪人猜拳。', 'I’m your Seric guide. I also love rock, paper, scissors.', 'left');
      case 'start': return line('你是第一次做动画，还是已经绑好了骨骼？', 'Is this your first animation, or do you have a rig?', 'talk', ['novice', 'rigged']);
      case 'novice': return line('可以先试试风向袋。算上根骨骼，一共就四根。', 'Try the windsock first. It has just four bones, including the root.', 'left', ['case', 'download'], '#demo/koi');
      case 'rigged': case 'stride': return line('看看走路的循环，留意两只脚落地的时间。', 'Watch when each foot lands in the walk cycle.', 'talk', ['leap', 'outfit'], '#demo/stride');
      case 'outfit': return line('等全息球升起来，试试换上红色外壳。', 'Try switching to the red shell as the hologram rises.', 'happy', ['case', 'koi'], '#demo/outfit');
      case 'leap': return line('把速度调到一半，就能看清起跳那一帧。', 'Set playback to half speed to study the takeoff.', 'talk', ['outfit', 'koi'], '#demo/leap');
      case 'koi': return line('打开线框，看看风向袋的末端怎么弯。', 'Turn on the wireframe to see the tip of the windsock bend.', 'talk', ['leap', 'case'], '#demo/koi');
      case 'case': return line('我喜欢招手那段。你看，手上还有架小飞行器。', 'I like the wave. See the little drone above the hand?', 'left', ['leap', 'outfit'], '#demo/portrait');
      case 'download': return line('丝线免费开源，桌面版支持 Windows 和 Linux。', 'Seric is free for Windows and Linux.', 'talk', ['start', 'case'], '#download');
      case 'play': case 'again': return line('石头、剪刀、布……你出什么？', 'Rock, paper, scissors… your move!', 'surprise', moves);
      case 'round': {
        const { move, result } = round;
        const verdict = [pick('平局！', 'Tie!'), pick('你赢啦！', 'You win!'), pick('我赢啦！', 'I win!')][result];
        const value = pick(...choices[move]);
        return line('我出' + value + '，' + verdict + '  你 ' + score[0] + ' 比 ' + score[1] + ' 我',
          value + '! ' + verdict + '  You ' + score[0] + ' – ' + score[1] + ' Me',
          ['left', 'surprise', 'happy'][result], ['again', 'talk', 'case']);
      }
      default: return line('这句我没听懂。想聊动画，还是来猜拳？', 'I missed that. Talk animation or play a round?', 'surprise', ['start', 'play', 'talk']);
    }
  }

  //选择按钮保持可聚焦，链接只指向站内固定页面。
  function show(key, touch, animate = true) {
    const { text, mood, next, link } = respond(key);
    last = key;
    reply.textContent = text;
    options.replaceChildren();
    if (link) {
      const a = document.createElement('a');
      a.href = link;
      a.textContent = link === '#download' ? pick('去下载 →', 'Download →')
        : link.startsWith('#editor') ? pick('看步骤 →', 'See steps →') : pick('打开案例 →', 'Open demo →');
      options.append(a);
    }
    for (const id of next) {
      const button = document.createElement('button');
      button.type = 'button';
      button.textContent = pick(...choices[id]);
      button.addEventListener('click', event => {
        say(id, null, button.textContent);
        if (event.detail === 0) options.firstElementChild.focus({ preventScroll: true });
      });
      options.append(button);
    }
    if (animate) react(mood, touch, Math.min(2.4, .55 + text.length * pick(.065, .026)));
  }

  //每局只在用户出拳时结算一次。
  function say(key, touch, message = '') {
    prompt.hidden = !message;
    prompt.textContent = message;
    if (key === 'pat') pats++;
    if (moves.includes(key)) {
      const index = Math.floor(Math.random() * 3);
      const result = (index - moves.indexOf(key) + 3) % 3;
      if (result) score[result - 1]++;
      round = { move: moves[index], result };
      key = 'round';
    }
    show(key, touch);
  }

  form.addEventListener('submit', event => {
    event.preventDefault();
    const message = input.value.trim();
    if (!message) return;
    say(intent(message, last), null, message);
    input.value = '';
  }, { signal });

  //保留当前对话和比分，刷新双语提示。
  function refreshLocale() {
    prompt.setAttribute('aria-label', pick('你的消息', 'Your message'));
    input.placeholder = pick('跟我聊聊，或问问丝线…', 'Chat or ask about Seric…');
    input.setAttribute('aria-label', input.placeholder);
    form.querySelector('[type="submit"]').setAttribute('aria-label', pick('发送', 'Send'));
    show(last || 'welcome', null, false);
  }
  refreshLocale();
  return { say, refreshLocale };
}
