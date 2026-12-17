// The tarot engine: the 78-card Rider-Waite deck, a fair three-card draw, and
// a reading for any of the twelve areas of life the astrological houses stand
// for. Pure (no React, no DOM), so it runs and is tested in Node.
//
// Each card's financial meaning is the Trade tab's; it answers the 2nd house
// (money). The other houses read the card's general meaning in their own
// words. How strongly a card speaks to a house follows the Golden Dawn's
// correspondences: every suit has an element, every Major Arcana card a sign,
// planet or element, and every house the sign, traditional ruler and element
// of its place in the natural zodiac (1st Aries … 12th Pisces).

import { CARD_ADVICE, COURT_ROLES, ELEMENT_FOCUS, ELEMENT_GIFTS, MAJOR_THEMES, RANK_EFFECTS, RANK_NAMES, RANKS, SUIT_IN_AREA, SUIT_TRAITS, type Rank } from './tarot-meanings';
import { CARD_TEXTS } from './tarot-cards';

export type Suit = 'wands' | 'cups' | 'swords' | 'pentacles';
export type Element = 'Fire' | 'Earth' | 'Air' | 'Water';
export type Sign =
  | 'Aries' | 'Taurus' | 'Gemini' | 'Cancer' | 'Leo' | 'Virgo'
  | 'Libra' | 'Scorpio' | 'Sagittarius' | 'Capricorn' | 'Aquarius' | 'Pisces';
export type Planet = 'Sun' | 'Moon' | 'Mercury' | 'Venus' | 'Mars' | 'Jupiter' | 'Saturn';
export type Position = 'past' | 'present' | 'future';

export interface TarotCard {
  name: string;
  arcana: 'major' | 'minor';
  suit?: Suit;
  number?: number;
  upright: string;
  reversed: string;
  symbol: string;
  imageUrl: string; // Public domain Rider-Waite tarot images
}

// Public domain Rider-Waite tarot images from Wikimedia Commons (1909)
// Minor arcana uses the A.E. Waite images with correct file hashes
const WIKI_BASE = 'https://upload.wikimedia.org/wikipedia/commons';

// Full 78-card Tarot deck with financial interpretations
export const TAROT_DECK: readonly TarotCard[] = [
  // Major Arcana (22 cards) - Wikimedia Commons Rider-Waite-Smith public domain images
  { name: 'The Fool', arcana: 'major', symbol: '0', imageUrl: `${WIKI_BASE}/9/90/RWS_Tarot_00_Fool.jpg`, upright: 'New investment opportunities await. Take calculated risks on emerging markets or new ventures. Fresh start for your portfolio.', reversed: 'Reckless speculation ahead. Avoid impulsive trades. Hidden risks in seemingly attractive deals.' },
  { name: 'The Magician', arcana: 'major', symbol: 'I', imageUrl: `${WIKI_BASE}/d/de/RWS_Tarot_01_Magician.jpg`, upright: 'You have all the tools for financial success. Time to execute your trading strategy with confidence. Manifest your goals.', reversed: 'Manipulation in the market. Watch for scams or misleading financial advice. Your skills may be underutilized.' },
  { name: 'The High Priestess', arcana: 'major', symbol: 'II', imageUrl: `${WIKI_BASE}/8/88/RWS_Tarot_02_High_Priestess.jpg`, upright: 'Trust your intuition on this trade. Hidden information will soon be revealed. Wait for the right moment.', reversed: 'Ignoring warning signs. Surface-level analysis is misleading you. Secrets affecting your investments.' },
  { name: 'The Empress', arcana: 'major', symbol: 'III', imageUrl: `${WIKI_BASE}/d/d2/RWS_Tarot_03_Empress.jpg`, upright: 'Abundance and growth in investments. Dividend stocks or income-generating assets favored. Nurture long-term holdings.', reversed: 'Financial stagnation. Overindulgence draining resources. Creative blocks in money matters.' },
  { name: 'The Emperor', arcana: 'major', symbol: 'IV', imageUrl: `${WIKI_BASE}/c/c3/RWS_Tarot_04_Emperor.jpg`, upright: 'Structure and discipline bring profits. Blue-chip stocks or established institutions favored. Authority over your finances.', reversed: 'Rigid thinking causing losses. Authoritarian market forces working against you. Loss of financial control.' },
  { name: 'The Hierophant', arcana: 'major', symbol: 'V', imageUrl: `${WIKI_BASE}/8/8d/RWS_Tarot_05_Hierophant.jpg`, upright: 'Traditional investments are safest now. Seek advice from financial experts. Conventional strategies will succeed.', reversed: 'Challenge the status quo. Traditional methods failing. Time for unconventional investment approaches.' },
  { name: 'The Lovers', arcana: 'major', symbol: 'VI', imageUrl: `${WIKI_BASE}/d/db/RWS_Tarot_06_Lovers.jpg`, upright: 'Partnership opportunities in business. Important financial choice ahead. Align investments with your values.', reversed: 'Disharmony in business partnerships. Poor financial choices. Conflicting investment goals.' },
  { name: 'The Chariot', arcana: 'major', symbol: 'VII', imageUrl: `${WIKI_BASE}/9/9b/RWS_Tarot_07_Chariot.jpg`, upright: 'Victory through determined action. Aggressive trading strategies will succeed. Drive toward financial goals.', reversed: 'Loss of direction in markets. Aggressive tactics backfiring. Need to regain control of portfolio.' },
  { name: 'Strength', arcana: 'major', symbol: 'VIII', imageUrl: `${WIKI_BASE}/f/f5/RWS_Tarot_08_Strength.jpg`, upright: 'Patience and persistence pay off. Hold through volatility. Inner strength to resist panic selling.', reversed: 'Self-doubt affecting decisions. Weakness in conviction. Fear dominating your trading.' },
  { name: 'The Hermit', arcana: 'major', symbol: 'IX', imageUrl: `${WIKI_BASE}/4/4d/RWS_Tarot_09_Hermit.jpg`, upright: 'Time for deep market research. Solitary analysis reveals opportunities. Wisdom through careful study.', reversed: 'Isolation from market realities. Over-analysis paralysis. Refusing helpful financial guidance.' },
  { name: 'Wheel of Fortune', arcana: 'major', symbol: 'X', imageUrl: `${WIKI_BASE}/3/3c/RWS_Tarot_10_Wheel_of_Fortune.jpg`, upright: 'Market cycles turning in your favor. Lucky break coming. Destiny shifting toward prosperity.', reversed: 'Bad luck in investments. Cycle turning against you. External forces disrupting plans.' },
  { name: 'Justice', arcana: 'major', symbol: 'XI', imageUrl: `${WIKI_BASE}/e/e0/RWS_Tarot_11_Justice.jpg`, upright: 'Fair dealings bring rewards. Legal matters resolved favorably. Balanced portfolio is key.', reversed: 'Unfair market conditions. Legal issues with investments. Imbalanced risk exposure.' },
  { name: 'The Hanged Man', arcana: 'major', symbol: 'XII', imageUrl: `${WIKI_BASE}/2/2b/RWS_Tarot_12_Hanged_Man.jpg`, upright: 'Pause before acting. See markets from new perspective. Sacrifice short-term for long-term gains.', reversed: 'Stalling too long. Missed opportunities from indecision. Unwilling to change approach.' },
  { name: 'Death', arcana: 'major', symbol: 'XIII', imageUrl: `${WIKI_BASE}/d/d7/RWS_Tarot_13_Death.jpg`, upright: 'End of a financial cycle. Transform your portfolio. Old strategies must die for new growth.', reversed: 'Resisting necessary change. Holding dead investments. Fear of financial transformation.' },
  { name: 'Temperance', arcana: 'major', symbol: 'XIV', imageUrl: `${WIKI_BASE}/f/f8/RWS_Tarot_14_Temperance.jpg`, upright: 'Balance and moderation in trading. Diversify holdings. Patient blending of strategies works.', reversed: 'Excessive risk-taking. Imbalanced portfolio. Lack of moderation in speculation.' },
  { name: 'The Devil', arcana: 'major', symbol: 'XV', imageUrl: `${WIKI_BASE}/5/55/RWS_Tarot_15_Devil.jpg`, upright: 'Beware of greed and addiction to trading. Material gains possible but at what cost? Examine your attachments.', reversed: 'Breaking free from bad financial habits. Releasing toxic investments. Liberation from debt.' },
  { name: 'The Tower', arcana: 'major', symbol: 'XVI', imageUrl: `${WIKI_BASE}/5/53/RWS_Tarot_16_Tower.jpg`, upright: 'Sudden market crash or disruption. False financial structures crumbling. Revelation through destruction.', reversed: 'Avoiding necessary upheaval. Delaying inevitable corrections. Fear of financial truth.' },
  { name: 'The Star', arcana: 'major', symbol: 'XVII', imageUrl: `${WIKI_BASE}/d/db/RWS_Tarot_17_Star.jpg`, upright: 'Hope and inspiration for investments. Follow your financial dreams. Renewal after difficulty.', reversed: 'Loss of faith in markets. Despair over finances. Disconnected from financial goals.' },
  { name: 'The Moon', arcana: 'major', symbol: 'XVIII', imageUrl: `${WIKI_BASE}/7/7f/RWS_Tarot_18_Moon.jpg`, upright: 'Illusion and uncertainty in markets. Hidden risks not yet visible. Trust intuition over data.', reversed: 'Clarity emerging from confusion. Fears about money unfounded. Deception being revealed.' },
  { name: 'The Sun', arcana: 'major', symbol: 'XIX', imageUrl: `${WIKI_BASE}/1/17/RWS_Tarot_19_Sun.jpg`, upright: 'Success and abundance assured. Positive returns on investments. Joy in financial achievements.', reversed: 'Temporary setbacks. Overconfidence in positions. Success delayed but not denied.' },
  { name: 'Judgement', arcana: 'major', symbol: 'XX', imageUrl: `${WIKI_BASE}/d/dd/RWS_Tarot_20_Judgement.jpg`, upright: 'Time to evaluate all investments. Make definitive financial decisions. Rebirth of your portfolio.', reversed: 'Poor self-evaluation. Refusing to learn from past losses. Delayed financial reckoning.' },
  { name: 'The World', arcana: 'major', symbol: 'XXI', imageUrl: `${WIKI_BASE}/f/ff/RWS_Tarot_21_World.jpg`, upright: 'Completion and success. Financial goals achieved. Global investment opportunities.', reversed: 'Incomplete financial journey. Lacking closure on deals. World markets against you.' },

  // Minor Arcana - Wands (Enterprise, Growth, Action)
  { name: 'Ace of Wands', arcana: 'minor', suit: 'wands', number: 1, symbol: 'A◇', imageUrl: `${WIKI_BASE}/1/11/Wands01.jpg`, upright: 'New business venture or investment opportunity. Creative financial inspiration. Growth sector emerging.', reversed: 'Delays in new ventures. Creative blocks in money-making. False starts.' },
  { name: 'Two of Wands', arcana: 'minor', suit: 'wands', number: 2, symbol: '2◇', imageUrl: `${WIKI_BASE}/0/0f/Wands02.jpg`, upright: 'Planning future investments. World markets open to you. Long-term financial vision.', reversed: 'Fear of expansion. Poor planning. Unexpected obstacles.' },
  { name: 'Three of Wands', arcana: 'minor', suit: 'wands', number: 3, symbol: '3◇', imageUrl: `${WIKI_BASE}/f/ff/Wands03.jpg`, upright: 'Expansion and progress. International investments favored. Ships coming in.', reversed: 'Delays in returns. Frustrated expansion plans. Limited growth.' },
  { name: 'Four of Wands', arcana: 'minor', suit: 'wands', number: 4, symbol: '4◇', imageUrl: `${WIKI_BASE}/a/a4/Wands04.jpg`, upright: 'Celebration of financial success. Stability achieved. Milestone reached.', reversed: 'Unstable foundations. Incomplete success. Transition period.' },
  { name: 'Five of Wands', arcana: 'minor', suit: 'wands', number: 5, symbol: '5◇', imageUrl: `${WIKI_BASE}/9/9d/Wands05.jpg`, upright: 'Competition in markets. Conflict over resources. Multiple challenges to overcome.', reversed: 'Avoiding competition. Internal conflicts. Compromise needed.' },
  { name: 'Six of Wands', arcana: 'minor', suit: 'wands', number: 6, symbol: '6◇', imageUrl: `${WIKI_BASE}/3/3b/Wands06.jpg`, upright: 'Victory and recognition. Successful trades. Public acknowledgment of success.', reversed: 'Delayed recognition. Private victory. Ego problems affecting decisions.' },
  { name: 'Seven of Wands', arcana: 'minor', suit: 'wands', number: 7, symbol: '7◇', imageUrl: `${WIKI_BASE}/e/e4/Wands07.jpg`, upright: 'Defending your position. Standing ground against market pressure. Maintain convictions.', reversed: 'Overwhelmed by competition. Giving up too easily. Exhaustion from defending.' },
  { name: 'Eight of Wands', arcana: 'minor', suit: 'wands', number: 8, symbol: '8◇', imageUrl: `${WIKI_BASE}/6/6b/Wands08.jpg`, upright: 'Swift movement in markets. Rapid gains. News affecting prices positively.', reversed: 'Delays and obstacles. Slow progress. Miscommunication.' },
  { name: 'Nine of Wands', arcana: 'minor', suit: 'wands', number: 9, symbol: '9◇', imageUrl: `${WIKI_BASE}/e/e7/Wands09.jpg`, upright: 'Resilience through challenges. Nearly at your goal. Stay vigilant.', reversed: 'Stubborn refusal to adapt. Paranoia in trading. Exhaustion.' },
  { name: 'Ten of Wands', arcana: 'minor', suit: 'wands', number: 10, symbol: '10◇', imageUrl: `${WIKI_BASE}/0/0b/Wands10.jpg`, upright: 'Heavy burden of responsibility. Overextended positions. Success with stress.', reversed: 'Delegating financial tasks. Releasing burdens. Avoiding responsibility.' },
  { name: 'Page of Wands', arcana: 'minor', suit: 'wands', symbol: 'P◇', imageUrl: `${WIKI_BASE}/6/6a/Wands11.jpg`, upright: 'New financial message or opportunity. Enthusiastic start. Learning about investments.', reversed: 'Hasty decisions. Bad financial news. Lack of direction.' },
  { name: 'Knight of Wands', arcana: 'minor', suit: 'wands', symbol: 'Kn◇', imageUrl: `${WIKI_BASE}/1/16/Wands12.jpg`, upright: 'Bold action in markets. Adventurous investments. Quick movement.', reversed: 'Reckless speculation. Haste causing losses. Delays in action.' },
  { name: 'Queen of Wands', arcana: 'minor', suit: 'wands', symbol: 'Q◇', imageUrl: `${WIKI_BASE}/0/0d/Wands13.jpg`, upright: 'Confident financial leadership. Courage in investments. Warmth attracts opportunities.', reversed: 'Demanding behavior. Jealousy affecting decisions. Self-doubt.' },
  { name: 'King of Wands', arcana: 'minor', suit: 'wands', symbol: 'K◇', imageUrl: `${WIKI_BASE}/c/ce/Wands14.jpg`, upright: 'Entrepreneurial success. Leadership in business. Bold vision executed.', reversed: 'Impulsive leadership. Ruthlessness. High expectations unmet.' },

  // Minor Arcana - Cups (Emotions, Relationships, Intuition)
  { name: 'Ace of Cups', arcana: 'minor', suit: 'cups', number: 1, symbol: 'A♡', imageUrl: `${WIKI_BASE}/3/36/Cups01.jpg`, upright: 'New emotional investment. Intuition guides profits. Heart-centered financial decisions.', reversed: 'Blocked intuition. Emotional losses. Self-love over money.' },
  { name: 'Two of Cups', arcana: 'minor', suit: 'cups', number: 2, symbol: '2♡', imageUrl: `${WIKI_BASE}/f/f8/Cups02.jpg`, upright: 'Profitable partnerships. Mutual financial benefit. Business harmony.', reversed: 'Partnership breakdowns. Imbalanced deals. Separation of assets.' },
  { name: 'Three of Cups', arcana: 'minor', suit: 'cups', number: 3, symbol: '3♡', imageUrl: `${WIKI_BASE}/7/7a/Cups03.jpg`, upright: 'Celebration of gains. Group investments succeed. Community prosperity.', reversed: 'Overindulgence. Gossip affecting business. Third-party complications.' },
  { name: 'Four of Cups', arcana: 'minor', suit: 'cups', number: 4, symbol: '4♡', imageUrl: `${WIKI_BASE}/3/35/Cups04.jpg`, upright: 'Contemplation of offers. Apathy toward opportunities. Need new perspective.', reversed: 'New awareness. Motivation returning. Seizing opportunities.' },
  { name: 'Five of Cups', arcana: 'minor', suit: 'cups', number: 5, symbol: '5♡', imageUrl: `${WIKI_BASE}/d/d7/Cups05.jpg`, upright: 'Mourning financial losses. Regret over decisions. Focus on what remains.', reversed: 'Moving on from losses. Acceptance. Finding new opportunities.' },
  { name: 'Six of Cups', arcana: 'minor', suit: 'cups', number: 6, symbol: '6♡', imageUrl: `${WIKI_BASE}/1/17/Cups06.jpg`, upright: 'Nostalgia affecting decisions. Past investments returning value. Gifts or inheritance.', reversed: 'Living in the past. Stuck in old patterns. Naive financial views.' },
  { name: 'Seven of Cups', arcana: 'minor', suit: 'cups', number: 7, symbol: '7♡', imageUrl: `${WIKI_BASE}/a/ae/Cups07.jpg`, upright: 'Many investment options. Illusions about wealth. Fantasy versus reality.', reversed: 'Clarity of choice. Grounded decisions. Cutting through illusion.' },
  { name: 'Eight of Cups', arcana: 'minor', suit: 'cups', number: 8, symbol: '8♡', imageUrl: `${WIKI_BASE}/6/60/Cups08.jpg`, upright: 'Walking away from investments. Seeking deeper meaning. Emotional withdrawal.', reversed: 'Fear of abandoning positions. Aimless drifting. Stagnation.' },
  { name: 'Nine of Cups', arcana: 'minor', suit: 'cups', number: 9, symbol: '9♡', imageUrl: `${WIKI_BASE}/2/24/Cups09.jpg`, upright: 'Wishes fulfilled. Satisfaction with returns. Emotional and material contentment.', reversed: 'Dissatisfaction despite gains. Greed. Unfulfilled desires.' },
  { name: 'Ten of Cups', arcana: 'minor', suit: 'cups', number: 10, symbol: '10♡', imageUrl: `${WIKI_BASE}/8/84/Cups10.jpg`, upright: 'Ultimate financial happiness. Family prosperity. Emotional wealth.', reversed: 'Broken dreams. Family financial conflicts. Misaligned values.' },
  { name: 'Page of Cups', arcana: 'minor', suit: 'cups', symbol: 'P♡', imageUrl: `${WIKI_BASE}/a/ad/Cups11.jpg`, upright: 'Intuitive financial messages. Creative opportunities. Emotional news about money.', reversed: 'Emotional immaturity in finance. Creative blocks. Bad news.' },
  { name: 'Knight of Cups', arcana: 'minor', suit: 'cups', symbol: 'Kn♡', imageUrl: `${WIKI_BASE}/f/fa/Cups12.jpg`, upright: 'Following heart in investments. Romantic approach to money. Proposals coming.', reversed: 'Unrealistic expectations. Moody decisions. Deception.' },
  { name: 'Queen of Cups', arcana: 'minor', suit: 'cups', symbol: 'Q♡', imageUrl: `${WIKI_BASE}/6/62/Cups13.jpg`, upright: 'Intuitive mastery of markets. Compassionate leadership. Emotional intelligence in trading.', reversed: 'Emotional manipulation. Codependency. Martyrdom.' },
  { name: 'King of Cups', arcana: 'minor', suit: 'cups', symbol: 'K♡', imageUrl: `${WIKI_BASE}/0/04/Cups14.jpg`, upright: 'Emotional balance in finance. Wise counsel. Diplomatic financial dealings.', reversed: 'Emotional volatility. Manipulation. Withdrawal.' },

  // Minor Arcana - Swords (Intellect, Conflict, Truth)
  { name: 'Ace of Swords', arcana: 'minor', suit: 'swords', number: 1, symbol: 'A†', imageUrl: `${WIKI_BASE}/1/1a/Swords01.jpg`, upright: 'Breakthrough in analysis. Clear thinking brings profits. Truth revealed.', reversed: 'Confusion. Miscommunication. Clouded judgment.' },
  { name: 'Two of Swords', arcana: 'minor', suit: 'swords', number: 2, symbol: '2†', imageUrl: `${WIKI_BASE}/9/9e/Swords02.jpg`, upright: 'Difficult financial decision. Stalemate. Need more information.', reversed: 'Information overload. Indecision resolved. Seeing truth.' },
  { name: 'Three of Swords', arcana: 'minor', suit: 'swords', number: 3, symbol: '3†', imageUrl: `${WIKI_BASE}/0/02/Swords03.jpg`, upright: 'Painful financial loss. Heartbreak in business. Sorrow but growth.', reversed: 'Recovery from loss. Releasing pain. Optimism returning.' },
  { name: 'Four of Swords', arcana: 'minor', suit: 'swords', number: 4, symbol: '4†', imageUrl: `${WIKI_BASE}/b/bf/Swords04.jpg`, upright: 'Rest from trading. Contemplation needed. Recovery period.', reversed: 'Restlessness. Forced back to action. Burnout warning.' },
  { name: 'Five of Swords', arcana: 'minor', suit: 'swords', number: 5, symbol: '5†', imageUrl: `${WIKI_BASE}/2/23/Swords05.jpg`, upright: 'Victory at a cost. Conflict in markets. Hollow wins.', reversed: 'Reconciliation. Learning from defeat. Moving past conflict.' },
  { name: 'Six of Swords', arcana: 'minor', suit: 'swords', number: 6, symbol: '6†', imageUrl: `${WIKI_BASE}/2/29/Swords06.jpg`, upright: 'Transition to better times. Moving on from losses. Calmer waters ahead.', reversed: 'Stuck in turbulence. Resistance to change. Unfinished business.' },
  { name: 'Seven of Swords', arcana: 'minor', suit: 'swords', number: 7, symbol: '7†', imageUrl: `${WIKI_BASE}/3/34/Swords07.jpg`, upright: 'Strategy and cunning needed. Beware of deception. Act alone.', reversed: 'Getting caught. Confession. Coming clean.' },
  { name: 'Eight of Swords', arcana: 'minor', suit: 'swords', number: 8, symbol: '8†', imageUrl: `${WIKI_BASE}/a/a7/Swords08.jpg`, upright: 'Feeling trapped in positions. Self-imposed limitations. Paralysis.', reversed: 'Freedom from restrictions. New perspective. Self-acceptance.' },
  { name: 'Nine of Swords', arcana: 'minor', suit: 'swords', number: 9, symbol: '9†', imageUrl: `${WIKI_BASE}/2/2f/Swords09.jpg`, upright: 'Anxiety over money. Nightmares about losses. Fear and worry.', reversed: 'Hope returning. Dealing with fears. Getting help.' },
  { name: 'Ten of Swords', arcana: 'minor', suit: 'swords', number: 10, symbol: '10†', imageUrl: `${WIKI_BASE}/d/d4/Swords10.jpg`, upright: 'Rock bottom reached. Painful ending. But dawn follows darkness.', reversed: 'Recovery beginning. Worst is over. Resisting inevitable ending.' },
  { name: 'Page of Swords', arcana: 'minor', suit: 'swords', symbol: 'P†', imageUrl: `${WIKI_BASE}/4/4c/Swords11.jpg`, upright: 'Vigilance in markets. New ideas. Curious investigation.', reversed: 'Scattered thinking. Gossip. Hasty conclusions.' },
  { name: 'Knight of Swords', arcana: 'minor', suit: 'swords', symbol: 'Kn†', imageUrl: `${WIKI_BASE}/b/b0/Swords12.jpg`, upright: 'Fast-moving opportunities. Ambitious action. Charging forward.', reversed: 'Hasty decisions. Aggression backfiring. Scattered energy.' },
  { name: 'Queen of Swords', arcana: 'minor', suit: 'swords', symbol: 'Q†', imageUrl: `${WIKI_BASE}/d/d4/Swords13.jpg`, upright: 'Clear boundaries in finance. Objective analysis. Independent thinking.', reversed: 'Cold calculations. Bitter isolation. Harsh judgments.' },
  { name: 'King of Swords', arcana: 'minor', suit: 'swords', symbol: 'K†', imageUrl: `${WIKI_BASE}/3/33/Swords14.jpg`, upright: 'Authority and expertise. Truth and justice in dealings. Clear leadership.', reversed: 'Misuse of power. Manipulation. Cruel tactics.' },

  // Minor Arcana - Pentacles (Material, Money, Physical)
  { name: 'Ace of Pentacles', arcana: 'minor', suit: 'pentacles', number: 1, symbol: 'A⬡', imageUrl: `${WIKI_BASE}/f/fd/Pents01.jpg`, upright: 'New financial opportunity. Seed money bears fruit. Material manifestation.', reversed: 'Lost opportunity. Poor planning. Greed blocking abundance.' },
  { name: 'Two of Pentacles', arcana: 'minor', suit: 'pentacles', number: 2, symbol: '2⬡', imageUrl: `${WIKI_BASE}/9/9f/Pents02.jpg`, upright: 'Balancing finances. Juggling investments. Adaptability needed.', reversed: 'Financial chaos. Over-committed. Losing balance.' },
  { name: 'Three of Pentacles', arcana: 'minor', suit: 'pentacles', number: 3, symbol: '3⬡', imageUrl: `${WIKI_BASE}/4/42/Pents03.jpg`, upright: 'Teamwork brings wealth. Skilled collaboration. Building foundations.', reversed: 'Poor teamwork. Lack of skill. Mediocre results.' },
  { name: 'Four of Pentacles', arcana: 'minor', suit: 'pentacles', number: 4, symbol: '4⬡', imageUrl: `${WIKI_BASE}/3/35/Pents04.jpg`, upright: 'Financial security. Conservation of resources. Holding positions.', reversed: 'Greed and hoarding. Fear of loss. Stinginess blocking flow.' },
  { name: 'Five of Pentacles', arcana: 'minor', suit: 'pentacles', number: 5, symbol: '5⬡', imageUrl: `${WIKI_BASE}/9/96/Pents05.jpg`, upright: 'Financial hardship. Feeling left out. Help is available if you ask.', reversed: 'Recovery from poverty. Finding resources. End of hard times.' },
  { name: 'Six of Pentacles', arcana: 'minor', suit: 'pentacles', number: 6, symbol: '6⬡', imageUrl: `${WIKI_BASE}/a/a6/Pents06.jpg`, upright: 'Generosity and charity. Balanced give and take. Fair distribution.', reversed: 'Strings attached. Debt. One-sided generosity.' },
  { name: 'Seven of Pentacles', arcana: 'minor', suit: 'pentacles', number: 7, symbol: '7⬡', imageUrl: `${WIKI_BASE}/6/6a/Pents07.jpg`, upright: 'Patience with investments. Long-term growth. Assessing progress.', reversed: 'Impatience. Poor returns. Wasted effort.' },
  { name: 'Eight of Pentacles', arcana: 'minor', suit: 'pentacles', number: 8, symbol: '8⬡', imageUrl: `${WIKI_BASE}/4/49/Pents08.jpg`, upright: 'Skill development pays off. Diligent work. Mastering craft.', reversed: 'Cutting corners. Lack of ambition. Poor quality work.' },
  { name: 'Nine of Pentacles', arcana: 'minor', suit: 'pentacles', number: 9, symbol: '9⬡', imageUrl: `${WIKI_BASE}/f/f0/Pents09.jpg`, upright: 'Financial independence. Luxury earned. Self-sufficiency.', reversed: 'Over-investment in material. Living beyond means. Setbacks.' },
  { name: 'Ten of Pentacles', arcana: 'minor', suit: 'pentacles', number: 10, symbol: '10⬡', imageUrl: `${WIKI_BASE}/4/42/Pents10.jpg`, upright: 'Lasting wealth. Family fortune. Legacy and inheritance.', reversed: 'Financial disputes. Family money conflicts. Unstable foundation.' },
  { name: 'Page of Pentacles', arcana: 'minor', suit: 'pentacles', symbol: 'P⬡', imageUrl: `${WIKI_BASE}/e/ec/Pents11.jpg`, upright: 'Financial news or opportunity. Student of markets. Practical dreams.', reversed: 'Lack of progress. Poor financial habits. Unrealistic goals.' },
  { name: 'Knight of Pentacles', arcana: 'minor', suit: 'pentacles', symbol: 'Kn⬡', imageUrl: `${WIKI_BASE}/d/d5/Pents12.jpg`, upright: 'Steady progress. Reliable returns. Methodical approach.', reversed: 'Stagnation. Laziness. Boredom with stability.' },
  { name: 'Queen of Pentacles', arcana: 'minor', suit: 'pentacles', symbol: 'Q⬡', imageUrl: `${WIKI_BASE}/8/88/Pents13.jpg`, upright: 'Practical wealth management. Nurturing investments. Abundance mindset.', reversed: 'Neglecting finances. Work-life imbalance. Smothering.' },
  { name: 'King of Pentacles', arcana: 'minor', suit: 'pentacles', symbol: 'K⬡', imageUrl: `${WIKI_BASE}/1/1c/Pents14.jpg`, upright: 'Financial mastery. Wealth and success. Security and abundance.', reversed: 'Materialism. Corruption. Financial tyranny.' },
];

/** Each card's meaning for any question: [upright, reversed], read after "points to". */
export const GENERAL_MEANINGS: Readonly<Record<string, readonly [string, string]>> = {
  'The Fool': ['a fresh start and a leap of faith', 'a reckless leap, or holding back out of fear'],
  'The Magician': ['skill, willpower and the means to make it happen', 'scattered talent, or someone playing tricks'],
  'The High Priestess': ['intuition and what is still hidden', 'an inner voice ignored, or secrets kept'],
  'The Empress': ['abundance, care and things growing', 'neglect, smothering, or growth held back'],
  'The Emperor': ['structure, authority and steady control', 'rigidity, or a struggle for control'],
  'The Hierophant': ['tradition, guidance and shared values', 'breaking with convention, or advice that no longer fits'],
  'The Lovers': ['a meaningful choice and a close bond', 'a mismatch, or a choice that pulls two ways'],
  'The Chariot': ['drive, focus and victory through effort', 'lost direction, or forcing things'],
  'Strength': ['quiet courage and patience', 'self-doubt, or temper getting the upper hand'],
  'The Hermit': ['reflection and looking for answers within', 'loneliness, or withdrawing too far'],
  'Wheel of Fortune': ['a turn of luck and a new cycle', 'a run of bad luck, or resisting change'],
  'Justice': ['fairness, truth and consequences', 'unfairness, or avoiding responsibility'],
  'The Hanged Man': ['a pause and a new way of seeing', 'stalling, or a sacrifice made in vain'],
  'Death': ['an ending that clears the way for something new', 'clinging to what is already over'],
  'Temperance': ['balance, patience and the middle way', 'excess, or things out of balance'],
  'The Devil': ['temptation, attachment and what binds you', 'breaking free from what held you'],
  'The Tower': ['sudden upheaval and a truth revealed', 'a crisis put off, or narrowly avoided'],
  'The Star': ['hope, healing and renewed faith', 'discouragement, or faith wavering'],
  'The Moon': ['uncertainty, illusion and vivid dreams', 'confusion clearing and fears fading'],
  'The Sun': ['joy, success and clarity', 'a success delayed or clouded'],
  'Judgement': ['a reckoning and a call to rise anew', 'self-doubt, or ignoring the call'],
  'The World': ['completion, fulfilment and a cycle closed', 'something left unfinished'],

  'Ace of Wands': ['a spark of inspiration and new energy', 'a false start, or energy that will not catch'],
  'Two of Wands': ['planning ahead and bold choices', 'fear of the unknown, or plans on hold'],
  'Three of Wands': ['expansion and looking further ahead', 'delays, or plans falling short'],
  'Four of Wands': ['celebration, homecoming and stability', 'unsettled ground, or a celebration postponed'],
  'Five of Wands': ['competition and clashing wills', 'conflict avoided, or tensions easing'],
  'Six of Wands': ['success and public recognition', 'recognition delayed, or pride before a fall'],
  'Seven of Wands': ['standing your ground', 'feeling overwhelmed, or giving up ground'],
  'Eight of Wands': ['swift movement and news on the way', 'delays and frustration'],
  'Nine of Wands': ['resilience and one last push', 'exhaustion, or guarding too hard'],
  'Ten of Wands': ['a heavy load carried too long', 'letting go of burdens'],
  'Page of Wands': ['enthusiasm and a new idea', 'restlessness, or ideas that go nowhere'],
  'Knight of Wands': ['bold, energetic action', 'haste and recklessness'],
  'Queen of Wands': ['confidence, warmth and determination', 'jealousy, or self-doubt'],
  'King of Wands': ['vision and leadership', 'impulsiveness, or overbearing ambition'],

  'Ace of Cups': ['new love and an open heart', 'blocked feelings, or emotional emptiness'],
  'Two of Cups': ['partnership and mutual attraction', 'imbalance, or a bond under strain'],
  'Three of Cups': ['friendship, celebration and community', 'overindulgence, or a third party'],
  'Four of Cups': ['apathy and offers passed over', 'renewed interest and openness'],
  'Five of Cups': ['regret and dwelling on loss', 'acceptance and moving on'],
  'Six of Cups': ['nostalgia, innocence and the past returning', 'being stuck in the past'],
  'Seven of Cups': ['many choices and wishful thinking', 'clarity and a firm choice'],
  'Eight of Cups': ['walking away to look for something deeper', 'fear of change, or drifting'],
  'Nine of Cups': ['contentment and a wish granted', 'smugness, or a wish that disappoints'],
  'Ten of Cups': ['harmony, family and lasting happiness', 'discord at home, or ideals not met'],
  'Page of Cups': ['a tender message and new feelings', 'emotional immaturity, or hurt feelings'],
  'Knight of Cups': ['romance, charm and an offer from the heart', 'moodiness, or promises that do not last'],
  'Queen of Cups': ['compassion and emotional wisdom', 'insecurity, or giving too much'],
  'King of Cups': ['emotional balance and calm counsel', 'moodiness, or feelings kept locked away'],

  'Ace of Swords': ['a breakthrough and a clear truth', 'confusion, or a harsh word'],
  'Two of Swords': ['a difficult choice and a stalemate', 'indecision broken, or too much to weigh'],
  'Three of Swords': ['heartbreak and a painful truth', 'healing and forgiveness'],
  'Four of Swords': ['rest and recovery', 'restlessness, or burnout'],
  'Five of Swords': ['conflict, and winning at a cost', 'making peace after a fight'],
  'Six of Swords': ['moving on to calmer waters', 'unfinished business, or resisting change'],
  'Seven of Swords': ['strategy, secrecy or deception', 'coming clean, or being found out'],
  'Eight of Swords': ['feeling trapped by your own thoughts', 'release from limits you set yourself'],
  'Nine of Swords': ['anxiety and sleepless worry', 'fears easing, or reaching out for help'],
  'Ten of Swords': ['a painful ending and rock bottom', 'recovery: the worst is over'],
  'Page of Swords': ['curiosity and new ideas', 'gossip, or hasty words'],
  'Knight of Swords': ['fast, determined action', 'rushing in without a plan'],
  'Queen of Swords': ['clear judgement and honest boundaries', 'coldness, or harsh judgement'],
  'King of Swords': ['authority, intellect and truth', 'abuse of power, or manipulation'],

  'Ace of Pentacles': ['a new opportunity on solid ground', 'a missed chance, or poor planning'],
  'Two of Pentacles': ['juggling priorities and adapting', 'overcommitment, or losing balance'],
  'Three of Pentacles': ['teamwork and skilled work', 'poor teamwork, or sloppy work'],
  'Four of Pentacles': ['security, saving and holding on', 'greed, or fear of loss'],
  'Five of Pentacles': ['hardship and feeling left out in the cold', 'recovery and help arriving'],
  'Six of Pentacles': ['generosity and fair give-and-take', 'strings attached, or one-sided giving'],
  'Seven of Pentacles': ['patience and long-term growth', 'impatience, or effort with little return'],
  'Eight of Pentacles': ['diligence and mastering a craft', 'cutting corners, or lack of focus'],
  'Nine of Pentacles': ['independence and well-earned comfort', 'overspending, or comfort that isolates'],
  'Ten of Pentacles': ['lasting security, family and legacy', 'family disputes, or an unstable foundation'],
  'Page of Pentacles': ['study and a practical new start', 'procrastination, or goals out of reach'],
  'Knight of Pentacles': ['steady, reliable progress', 'stagnation, or boredom'],
  'Queen of Pentacles': ['practical care and nurturing', 'neglect, or work crowding out life'],
  'King of Pentacles': ['abundance, security and mastery', 'materialism, or stubbornness'],
};

/** The Golden Dawn's attribution of each Major Arcana card to a sign, a planet or an element. */
export const MAJOR_CORRESPONDENCES: Readonly<Record<string, Sign | Planet | Element>> = {
  'The Fool': 'Air', 'The Magician': 'Mercury', 'The High Priestess': 'Moon', 'The Empress': 'Venus',
  'The Emperor': 'Aries', 'The Hierophant': 'Taurus', 'The Lovers': 'Gemini', 'The Chariot': 'Cancer',
  'Strength': 'Leo', 'The Hermit': 'Virgo', 'Wheel of Fortune': 'Jupiter', 'Justice': 'Libra',
  'The Hanged Man': 'Water', 'Death': 'Scorpio', 'Temperance': 'Sagittarius', 'The Devil': 'Capricorn',
  'The Tower': 'Mars', 'The Star': 'Aquarius', 'The Moon': 'Pisces', 'The Sun': 'Sun',
  'Judgement': 'Fire', 'The World': 'Saturn',
};

const SIGN_ELEMENTS: Readonly<Record<Sign, Element>> = {
  Aries: 'Fire', Taurus: 'Earth', Gemini: 'Air', Cancer: 'Water', Leo: 'Fire', Virgo: 'Earth',
  Libra: 'Air', Scorpio: 'Water', Sagittarius: 'Fire', Capricorn: 'Earth', Aquarius: 'Air', Pisces: 'Water',
};
const SUIT_ELEMENTS: Readonly<Record<Suit, Element>> = { wands: 'Fire', cups: 'Water', swords: 'Air', pentacles: 'Earth' };
/** Elemental dignities: Fire and Air feed each other, as Water and Earth do; Fire and Water, Air and Earth clash. */
const FRIENDLY: Readonly<Record<Element, Element>> = { Fire: 'Air', Air: 'Fire', Water: 'Earth', Earth: 'Water' };
const CONTRARY: Readonly<Record<Element, Element>> = { Fire: 'Water', Water: 'Fire', Air: 'Earth', Earth: 'Air' };
const ELEMENTS: readonly string[] = ['Fire', 'Earth', 'Air', 'Water'];

export type LifeAreaId =
  | 'self' | 'money' | 'communication' | 'home' | 'romance' | 'health'
  | 'partnership' | 'transformation' | 'travel' | 'career' | 'friends' | 'inner';

export interface LifeArea {
  id: LifeAreaId;
  house: number;
  title: string;
  /** The house's traditional Latin name, and what it means. */
  latin: string;
  latinMeaning: string;
  /** What the house governs. */
  covers: string;
  /** How a reading names the area: "in your finances". */
  inYour: string;
  sign: Sign;
  /** The traditional ruler of the house's sign. */
  ruler: Planet;
  element: Element;
}

/**
 * The twelve houses as areas of life. Meanings, Latin names and signs follow
 * the houses' traditional outline (Wikipedia, "House (astrology)": the
 * "Qualities" table and the twelve house sections); elements follow the
 * triplicities (Fire 1, 5, 9; Earth 2, 6, 10; Air 3, 7, 11; Water 4, 8, 12).
 */
export const LIFE_AREAS: readonly LifeArea[] = [
  { id: 'self', house: 1, title: 'Self & identity', latin: 'Vita', latinMeaning: 'life', covers: 'who you are, your body and how you come across', inYour: 'in how you see and present yourself', sign: 'Aries', ruler: 'Mars', element: 'Fire' },
  { id: 'money', house: 2, title: 'Money & possessions', latin: 'Lucrum', latinMeaning: 'gain', covers: 'income, possessions and self-worth', inYour: 'in your finances', sign: 'Taurus', ruler: 'Venus', element: 'Earth' },
  { id: 'communication', house: 3, title: 'Communication & learning', latin: 'Fratres', latinMeaning: 'brothers', covers: 'conversations, learning, siblings and your neighbourhood', inYour: 'in your conversations and learning', sign: 'Gemini', ruler: 'Mercury', element: 'Air' },
  { id: 'home', house: 4, title: 'Home & family', latin: 'Genitor', latinMeaning: 'parent', covers: 'home, family, roots and emotional security', inYour: 'at home and in your family', sign: 'Cancer', ruler: 'Moon', element: 'Water' },
  { id: 'romance', house: 5, title: 'Romance & creativity', latin: 'Nati', latinMeaning: 'children', covers: 'love affairs, creativity, children and play', inYour: 'in romance and creativity', sign: 'Leo', ruler: 'Sun', element: 'Fire' },
  { id: 'health', house: 6, title: 'Health & daily work', latin: 'Valetudo', latinMeaning: 'health', covers: 'health, daily routines and the work you do', inYour: 'in your health and daily work', sign: 'Virgo', ruler: 'Mercury', element: 'Earth' },
  { id: 'partnership', house: 7, title: 'Love & partnerships', latin: 'Uxor', latinMeaning: 'spouse', covers: 'marriage, committed relationships, business partners and contracts', inYour: 'in your relationships and partnerships', sign: 'Libra', ruler: 'Venus', element: 'Air' },
  { id: 'transformation', house: 8, title: 'Shared money & transformation', latin: 'Mors', latinMeaning: 'death', covers: 'intimacy, shared money, debts, inheritance and deep change', inYour: 'in intimacy, shared money and deep change', sign: 'Scorpio', ruler: 'Mars', element: 'Water' },
  { id: 'travel', house: 9, title: 'Travel, study & beliefs', latin: 'Iter', latinMeaning: 'journey', covers: 'long journeys, higher learning, faith and philosophy', inYour: 'in travel, study and your beliefs', sign: 'Sagittarius', ruler: 'Jupiter', element: 'Fire' },
  { id: 'career', house: 10, title: 'Career & reputation', latin: 'Regnum', latinMeaning: 'kingdom', covers: 'career, ambition, reputation and standing', inYour: 'in your career and reputation', sign: 'Capricorn', ruler: 'Saturn', element: 'Earth' },
  { id: 'friends', house: 11, title: 'Friends & hopes', latin: 'Benefacta', latinMeaning: 'support', covers: 'friends, groups, community and your hopes for the future', inYour: 'among your friends and in your hopes', sign: 'Aquarius', ruler: 'Saturn', element: 'Air' },
  { id: 'inner', house: 12, title: 'Inner life & the hidden', latin: 'Carcer', latinMeaning: 'prison', covers: 'the subconscious, solitude, spirituality and what is hidden', inYour: 'in your inner life and what is hidden', sign: 'Pisces', ruler: 'Jupiter', element: 'Water' },
];

/**
 * Wikimedia's 330 px wide copy of a card's scan: sharp on a 164 px card at
 * twice the pixel density, and about a tenth of the full scan's size.
 */
export function cardThumbnail(card: TarotCard): string {
  const file = card.imageUrl.slice(card.imageUrl.lastIndexOf('/') + 1);
  return `${card.imageUrl.replace('/wikipedia/commons/', '/wikipedia/commons/thumb/')}/330px-${file}`;
}

export interface DrawnCard {
  card: TarotCard;
  reversed: boolean;
  position: Position;
}

const POSITIONS: readonly Position[] = ['past', 'present', 'future'];

/** Shuffles the whole deck (Fisher–Yates) and draws three cards, each upright or reversed. */
export function drawSpread(random: () => number = Math.random): DrawnCard[] {
  const deck = [...TAROT_DECK];
  for (let i = deck.length - 1; i > 0; i--) {
    const j = Math.floor(random() * (i + 1));
    [deck[i], deck[j]] = [deck[j], deck[i]];
  }
  return POSITIONS.map((position, index) => ({ card: deck[index], reversed: random() > 0.5, position }));
}

export const ordinal = (n: number): string => `${n}${n === 1 ? 'st' : n === 2 ? 'nd' : n === 3 ? 'rd' : 'th'}`;
const capitalize = (text: string): string => text.charAt(0).toUpperCase() + text.slice(1);
const article = (word: string): string => (/^[AEIOU]/.test(word) ? 'an' : 'a');
const isElement = (value: string | undefined): value is Element => value !== undefined && ELEMENTS.includes(value);
const isSign = (value: string | undefined): value is Sign => value !== undefined && value in SIGN_ELEMENTS;

/** A card's element: its suit's, or for a Major Arcana card its sign's or its own; none for a planet. */
export function elementOf(card: TarotCard): Element | null {
  if (card.suit) return SUIT_ELEMENTS[card.suit];
  const correspondence = MAJOR_CORRESPONDENCES[card.name];
  if (isSign(correspondence)) return SIGN_ELEMENTS[correspondence];
  return isElement(correspondence) ? correspondence : null;
}

/**
 * How a card stands to a house: at home when it is a Major Arcana card of the
 * house's own sign or ruler, otherwise by elemental dignity.
 */
export type Affinity = 'home' | 'same' | 'friendly' | 'contrary' | 'neutral';

export function cardAffinity(card: TarotCard, area: LifeArea): Affinity {
  const correspondence = card.arcana === 'major' ? MAJOR_CORRESPONDENCES[card.name] : undefined;
  if (correspondence === area.sign || correspondence === area.ruler) return 'home';
  const element = elementOf(card);
  if (element === null) return 'neutral';
  if (element === area.element) return 'same';
  if (FRIENDLY[element] === area.element) return 'friendly';
  if (CONTRARY[element] === area.element) return 'contrary';
  return 'neutral';
}

function affinityNote(card: TarotCard, area: LifeArea, affinity: Affinity): string {
  const house = `${ordinal(area.house)} house`;
  if (affinity === 'home') {
    const correspondence = MAJOR_CORRESPONDENCES[card.name];
    const role = correspondence === area.sign ? 'sign' : 'ruler';
    return `${card.name} belongs to ${correspondence}, the ${role} of the ${house}: the strongest sign the cards can give on this question.`;
  }
  const element = elementOf(card);
  if (element === null) return 'A Major Arcana card: a turning point larger than everyday events.';
  switch (affinity) {
    case 'same': return `${capitalize(article(element))} ${element} card in ${article(element)} ${element} house: it speaks directly to this question.`;
    case 'friendly': return `${element} supports the ${area.element} of the ${house}: a helpful influence.`;
    case 'contrary': return `${element} works against the ${area.element} of the ${house}: expect friction before it settles.`;
    default: return `${element} sits neutrally with the ${area.element} of the ${house}.`;
  }
}

const COURTS: readonly string[] = ['page', 'knight', 'queen', 'king'];

/** A minor card's rank (Ace 1 … Ten 10, or a court card); none for the Major Arcana. */
export function rankOf(card: TarotCard): Rank | null {
  if (card.arcana === 'major') return null;
  if (card.number !== undefined && card.number >= 1 && card.number <= 10) return card.number as Rank;
  const court = card.name.split(' ')[0].toLowerCase();
  return COURTS.includes(court) ? (court as Rank) : null;
}

export interface CardReading {
  /** What the card's picture shows. */
  image: string;
  /** What the card means, upright or reversed. */
  essence: string;
  /** What it means in this area, at this position. */
  meaning: string;
  /** A question to ask yourself. */
  question: string;
  /** What the reading rests on: rank and suit, or the card's planet, sign or element. */
  why: string;
  /** What to do with it. */
  advice: string;
  affinity: Affinity;
  /** How the card stands to the house. */
  note: string;
}

const label = ({ card, reversed }: DrawnCard): string => `${card.name}${reversed ? ' reversed' : ''}`;
/** A card's meaning for any question; the deck's financial text if a card had none. */
const generalMeaning = ({ card, reversed }: DrawnCard): string =>
  GENERAL_MEANINGS[card.name]?.[reversed ? 1 : 0] ?? (reversed ? card.reversed : card.upright);
const adviceOf = ({ card, reversed }: DrawnCard): string => CARD_ADVICE[card.name]?.[reversed ? 1 : 0] ?? '';

/** At home in the house, a Major Arcana card's planet or sign is named by the house note instead. */
function whyOf({ card, reversed }: DrawnCard, atHome: boolean): string {
  const rank = rankOf(card);
  const sentences = rank !== null && card.suit
    ? [`${RANKS[rank].plural} stand for ${RANKS[rank].meaning}.`, `${capitalize(card.suit)} are the suit of ${elementOf(card)}.`]
    : atHome ? [] : [`${card.name} is the card of ${MAJOR_CORRESPONDENCES[card.name]}.`];
  if (reversed) sentences.push('Reversed, its energy is blocked, delayed or turned inward.');
  return sentences.join(' ');
}

const POSITION_HEADS: Readonly<Record<Position, string>> = {
  past: 'What brought you here',
  present: 'Where you stand now',
  future: 'Where this is heading',
};

/** What the card is about in this area: its suit read for the area and what its rank does there, or its archetype. */
function lensOf({ card }: DrawnCard, area: LifeArea): string {
  const rank = rankOf(card);
  if (rank === null || !card.suit) return `${card.name} stands for ${MAJOR_THEMES[card.name]}, and here it acts on ${area.covers}.`;
  const focus = `${SUIT_IN_AREA[card.suit][area.id].replace(': ', ' (')})`;
  return `${capitalize(card.suit)} stand for ${focus}, and the ${RANK_NAMES[rank]} ${RANK_EFFECTS[rank]}.`;
}

/** One card read for one area of life. Money keeps the Trade tab's financial meanings. */
export function interpretCard(drawn: DrawnCard, area: LifeArea): CardReading {
  const { card, reversed, position } = drawn;
  const text = CARD_TEXTS[card.name];
  const head = `${POSITION_HEADS[position]}, ${area.inYour}`;
  const meaning = area.id === 'money'
    ? `${head}: ${reversed ? card.reversed : card.upright} ${lensOf(drawn, area)}`
    : `${head}: ${lensOf(drawn, area)}`;
  const affinity = cardAffinity(card, area);
  return {
    image: text?.image ?? '',
    essence: (reversed ? text?.reversed : text?.upright) ?? `${capitalize(generalMeaning(drawn))}.`,
    meaning,
    question: text?.question ?? '',
    why: whyOf(drawn, affinity === 'home'),
    advice: adviceOf(drawn),
    affinity,
    note: affinityNote(card, area, affinity),
  };
}

export interface SpreadReading {
  /** How the cards lead into one another. */
  story: string;
  /** What dominates, what is missing, how the cards sit in the house. */
  balance: string;
  /** What to do: the present and future cards' advice, and the past's if it is unsettled. */
  advice: readonly { when: string; text: string }[];
}

/** One step of the story, read by the elements of the two cards (their dignity). */
function transition(from: DrawnCard, to: DrawnCard): string {
  const pair = `From ${label(from)} to ${label(to)}`;
  const a = elementOf(from.card);
  const b = elementOf(to.card);
  if (a === null || b === null) {
    const turn = a === null ? from : to;
    return `${pair}, the story turns on ${turn.card.name}, the card of ${MAJOR_CORRESPONDENCES[turn.card.name]}: a planet's force rather than a gradual flow.`;
  }
  if (a === b) return `${pair}, ${a} carries on: the same theme continues and deepens.`;
  if (FRIENDLY[a] === b) return `${pair}, ${a} feeds ${b}: one leads naturally into the next.`;
  if (CONTRARY[a] === b) return `${pair}, ${a} meets ${b}, and the two work against each other: this step is not smooth.`;
  return `${pair}, ${a} gives way to ${b}, neither helping nor hindering.`;
}

function storyOf(cards: readonly [DrawnCard, DrawnCard, DrawnCard], area: LifeArea): string {
  const [past, present, future] = cards;
  const majors = cards.filter(c => c.card.arcana === 'major').length;
  const sentences = [[
    `No Major Arcana cards: this reading is about everyday choices ${area.inYour}.`,
    `One Major Arcana card marks a pivotal moment ${area.inYour}.`,
    `Two Major Arcana cards: important changes are under way ${area.inYour}.`,
    `Three Major Arcana cards: this is a turning point ${area.inYour}, bigger than everyday events.`,
  ][majors]];
  // A planet's card in the middle turns the whole story; otherwise read each step by its elements.
  if (present.card.arcana === 'major' && elementOf(present.card) === null) {
    sentences.push(`${label(present)} stands between ${label(past)} and ${label(future)}: as the card of ${MAJOR_CORRESPONDENCES[present.card.name]}, a planet, it turns the story rather than letting it flow.`);
  } else {
    sentences.push(transition(past, present), transition(present, future));
  }

  // Numbered cards rising or falling: a matter developing, or going back to an earlier stage.
  const numbers = cards.map(c => rankOf(c.card)).filter((rank): rank is Rank => typeof rank === 'number');
  if (numbers.length >= 2) {
    const first = numbers[0] as number;
    const last = numbers[numbers.length - 1] as number;
    if (last > first) sentences.push(`The numbers rise from ${first} to ${last}: the matter is moving towards completion.`);
    else if (last < first) sentences.push(`The numbers fall from ${first} to ${last}: things are going back to an earlier stage, to be done again.`);
    else sentences.push(`The ${RANKS[first as Rank].plural.toLowerCase()} repeat: the same lesson is coming round again.`);
  }

  // A court card is often a person, or a side of you.
  const court = cards.find(c => {
    const rank = rankOf(c.card);
    return rank === 'page' || rank === 'knight' || rank === 'queen' || rank === 'king';
  });
  if (court?.card.suit) {
    const role = COURT_ROLES[rankOf(court.card) as 'page' | 'knight' | 'queen' | 'king'];
    sentences.push(`${court.card.name} may stand for a person in this story: someone ${role}, ${SUIT_TRAITS[court.card.suit]}; or for that side of you.`);
  }
  return sentences.join(' ');
}

const ELEMENT_ORDER: readonly Element[] = ['Fire', 'Water', 'Air', 'Earth'];
/** "A", "A or B", "A, B or C". */
const listOf = (words: readonly string[], conjunction: string): string =>
  words.length < 2 ? words.join('') : `${words.slice(0, -1).join(', ')} ${conjunction} ${words[words.length - 1]}`;

function balanceOf(cards: readonly [DrawnCard, DrawnCard, DrawnCard], area: LifeArea): string {
  const [, , future] = cards;
  const sentences: string[] = [];

  const elements = cards.map(c => elementOf(c.card)).filter((element): element is Element => element !== null);
  const leading = ELEMENT_ORDER.find(element => elements.filter(e => e === element).length >= 2);
  if (leading) {
    const count = elements.filter(e => e === leading).length;
    sentences.push(`${leading} leads, in ${count} of the 3 cards: this question turns on ${ELEMENT_FOCUS[leading]}.`);
  }
  const missing = ELEMENT_ORDER.filter(element => !elements.includes(element));
  if (missing.length > 0 && missing.length < 4) {
    const gifts = listOf(missing.map(element => ELEMENT_GIFTS[element]), 'and');
    sentences.push(`No ${listOf(missing, 'or')} card: ${gifts} ${missing.length === 1 ? 'is' : 'are'} not yet part of the picture.`);
  }

  // Fit with the house says how strongly the cards speak to the question, not whether the news is good.
  const affinities = cards.map(c => cardAffinity(c.card, area));
  const easy = affinities.filter(a => a === 'home' || a === 'same' || a === 'friendly').length;
  const hard = affinities.filter(a => a === 'contrary').length;
  const house = `${ordinal(area.house)} house`;
  if (hard >= 2) sentences.push(`Most of the cards pull against the ${house}: expect friction, and go slowly.`);
  else if (easy >= 2 && hard === 0) sentences.push(`The cards sit easily in the ${house}: they speak clearly to this question.`);
  else sentences.push(`The cards are mixed in the ${house}: some fit it, some pull against it.`);

  const reversed = cards.filter(c => c.reversed).length;
  if (reversed >= 2) sentences.push(`${reversed} cards are reversed: much here is blocked or turned inward, so reflect before acting.`);
  else if (reversed === 1 && future.reversed) sentences.push('Only the outcome card is reversed: unless something changes, the result is delayed or turned inward.');
  else if (reversed === 0) sentences.push('No card is reversed: the message is direct, so take it as it stands.');
  return sentences.join(' ');
}

function adviceFor(cards: readonly [DrawnCard, DrawnCard, DrawnCard]): SpreadReading['advice'] {
  const [past, present, future] = cards;
  return [
    ...(past.reversed ? [{ when: 'To settle the past', text: adviceOf(past) }] : []),
    { when: 'Now', text: adviceOf(present) },
    { when: 'Looking ahead', text: adviceOf(future) },
  ];
}

/** The whole spread read together for one area of life; null without three cards. */
export function readSpread(cards: readonly DrawnCard[], area: LifeArea): SpreadReading | null {
  const [past, present, future] = cards;
  if (!past || !present || !future) return null;
  const spread = [past, present, future] as const;
  return { story: storyOf(spread, area), balance: balanceOf(spread, area), advice: adviceFor(spread) };
}
