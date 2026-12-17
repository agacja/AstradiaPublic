// TODO(redesign): what POST /api/astrology/oracle answers for the chart of
// `builder` in server-rust/src/platform/oracle/tests.rs (written by its
// ignored `fixture` test on 2 December 2026): the wealth, career and love
// readings of one chart, worked out on the server. Delete with the rest of
// src/mocks.
import type { OracleReading } from '../../utils/api';

export const ORACLE: OracleReading & { success: boolean } = {
  "success": true,
  "wealth": {
    "western": {
      "score": 79,
      "label": "Strong wealth signatures",
      "lead": "Your strongest wealth sign: A strong ruler of your money.",
      "signs": [
        {
          "id": "second-ruler",
          "title": "A strong ruler of your money",
          "tag": "Billionaire aspect",
          "power": "Very strong",
          "detail": "Venus rules your 2nd house and stands in Capricorn in your 10th house, in harmony with Jupiter.",
          "text": "The planet that rules your 2nd house is strong, or works with Jupiter or Venus. Traditional astrology reads your money from this planet first."
        },
        {
          "id": "money-career",
          "title": "Money through your career",
          "tag": "Wealth aspect",
          "power": "Very strong",
          "detail": "Venus in Capricorn, the ruler of your 2nd house, stands in your 10th.",
          "text": "The rulers of your house of money and your house of career are joined. What you earn grows from your work and your name."
        },
        {
          "id": "venus-jupiter",
          "title": "Venus with Jupiter",
          "tag": "Billionaire aspect",
          "power": "Strong",
          "detail": "Venus in Capricorn trine Jupiter in Virgo, 0.0° from exact.",
          "text": "The two planets of good fortune touch. Ease with money: what you value finds you, and you know how to enjoy it and make it more.",
          "famous": [
            "Mark Zuckerberg",
            "Larry Ellison",
            "Larry Page",
            "Sergey Brin",
            "Steve Ballmer",
            "Michael Bloomberg",
            "Oprah Winfrey",
            "Michael Dell",
            "Steve Jobs"
          ]
        },
        {
          "id": "saturn-career",
          "title": "Saturn at the top",
          "tag": "Wealth aspect",
          "power": "Very strong",
          "detail": "Saturn in Capricorn, in your 10th house.",
          "text": "Saturn in your 10th house: success that comes slowly, through discipline, and stays."
        },
        {
          "id": "strong-benefic",
          "title": "A lucky planet at its best",
          "tag": "Wealth aspect",
          "power": "Very strong",
          "detail": "Venus in Capricorn, strong by sign and house.",
          "text": "Venus or Jupiter strong by sign and house: the planets of good fortune can give fully.",
          "famous": [
            "Warren Buffett",
            "Steve Ballmer",
            "Carlos Slim"
          ]
        },
        {
          "id": "money-shared",
          "title": "Your money and other people's",
          "tag": "Wealth aspect",
          "power": "Light",
          "detail": "Venus rules your 2nd house and Mars your 8th. Venus in Capricorn sextile Mars in Pisces, 5.0° from exact.",
          "text": "The rulers of your 2nd and 8th houses are joined: your own money grows through partners, investors, loans or inheritance."
        },
        {
          "id": "neptune-dream",
          "title": "Imagination that pays",
          "tag": "Wealth aspect",
          "power": "Strong",
          "detail": "Venus in Capricorn sextile Neptune in Scorpio, 0.0° from exact.",
          "text": "Neptune in harmony with Jupiter or Venus: faith and imagination that draw opportunities to you.",
          "famous": [
            "Bill Gates",
            "Elon Musk",
            "Larry Page",
            "Sergey Brin",
            "Michael Bloomberg",
            "Jensen Huang",
            "Gautam Adani",
            "Françoise Bettencourt Meyers"
          ]
        },
        {
          "id": "neptune-lights",
          "title": "A dream people buy into",
          "tag": "Wealth aspect",
          "power": "Light",
          "detail": "Sun in Aquarius square Neptune in Scorpio, 0.0° from exact.",
          "text": "Neptune touches your Sun or Moon: a feel for what the crowd dreams of, behind fortunes made in media, design and brands."
        }
      ]
    },
    "vedic": {
      "score": 77,
      "label": "Strong wealth signatures",
      "lead": "Your strongest wealth sign: Dhana yoga.",
      "signs": [
        {
          "id": "dhana-yoga",
          "title": "Dhana yoga",
          "tag": "Great wealth yoga",
          "power": "Very strong",
          "detail": "Saturn, lord of your 11th, and the Moon, lord of your 5th: Saturn in Sagittarius and the Moon in Gemini aspect each other.",
          "text": "The lords of your houses of wealth and gains are joined to the lords of fortune, the 5th and 9th. Parashara's own combination for riches: the stronger the planets, the larger the wealth."
        },
        {
          "id": "vasumati",
          "title": "Vasumati yoga",
          "tag": "Wealth yoga",
          "power": "Strong",
          "detail": "Jupiter in Leo, Venus in Sagittarius and Mercury in Sagittarius in your houses of growth.",
          "text": "The benefics stand in your houses of growth, the 3rd, 6th, 10th and 11th. Rao writes that it gives abundant wealth that keeps growing."
        },
        {
          "id": "raja-yoga",
          "title": "Raja yoga",
          "tag": "Wealth yoga",
          "power": "Strong",
          "detail": "Mercury, lord of your 7th, and the Moon, lord of your 5th: Mercury in Sagittarius and the Moon in Gemini aspect each other.",
          "text": "The lord of a kendra is joined to the lord of a trikona: power and prosperity together. With the 9th and 10th lords it is the best of them."
        },
        {
          "id": "wealth-strong",
          "title": "A strong house of wealth",
          "tag": "Wealth yoga",
          "power": "Very strong",
          "detail": "Mars, lord of your 2nd house, strong in Pisces in your 1st house.",
          "text": "Your 2nd house of wealth is strong: savings, family money and what you keep."
        },
        {
          "id": "adhi",
          "title": "Adhi yoga",
          "tag": "Wealth yoga",
          "power": "Strong",
          "detail": "Venus in Sagittarius and Mercury in Sagittarius in the 6th, 7th and 8th houses from your Moon.",
          "text": "The benefics stand in the 6th, 7th and 8th houses from your Moon. Authority and the wealth that comes with it."
        },
        {
          "id": "gains-strong",
          "title": "A strong house of gains",
          "tag": "Wealth yoga",
          "power": "Strong",
          "detail": "Saturn, lord of your 11th house, strong in Sagittarius in your 10th house.",
          "text": "Your 11th house of gains is strong. Rao writes that it must be, for material gains to come."
        }
      ]
    }
  },
  "career": {
    "western": {
      "lead": "Your chart points most to public life and politics, then to research and investigation and to leading and founding.",
      "style": "Your Midheaven in Capricorn: you do best climbing a structure and carrying authority.",
      "paths": [
        {
          "id": "public",
          "title": "Public life and politics",
          "fit": "Strong fit",
          "roles": [
            "Politician",
            "Diplomat",
            "Civil servant",
            "Campaigner"
          ],
          "text": "You care about the many, and the many notice you. Politics, government and public causes suit you.",
          "reasons": [
            "Saturn in Capricorn, in your 10th house of career.",
            "Saturn rules your Midheaven and stands in Capricorn in your 10th house.",
            "Your Midheaven, the peak of your chart, in Capricorn.",
            "Your Sun in your 11th house."
          ]
        },
        {
          "id": "science",
          "title": "Research and investigation",
          "fit": "Strong fit",
          "roles": [
            "Researcher",
            "Investigator",
            "Analyst",
            "Scientist"
          ],
          "text": "You want to find out what is really true, and you have the patience and the nerve to dig. Research, investigation, analysis and science suit you.",
          "reasons": [
            "Saturn in Capricorn, in your 10th house of career.",
            "Saturn rules your Midheaven and stands in Capricorn in your 10th house.",
            "Mercury in Capricorn conjunct Saturn in Capricorn, 5.0° from exact.",
            "Mercury in Capricorn trine Pluto in Virgo, 5.0° from exact."
          ]
        },
        {
          "id": "lead",
          "title": "Leading and founding",
          "fit": "Strong fit",
          "roles": [
            "Founder",
            "Chief executive",
            "Manager",
            "Entrepreneur"
          ],
          "text": "You are built to decide and to carry responsibility. Charts like yours do well running a company, a team or a venture of their own.",
          "reasons": [
            "Saturn rules your Midheaven and stands in Capricorn in your 10th house.",
            "Saturn in Capricorn, in your 10th house of career.",
            "Your Midheaven, the peak of your chart, in Capricorn.",
            "Mars rising at your birth: a planet on an angle leads the chart."
          ]
        }
      ],
      "close": [
        "Art and design"
      ],
      "careers": [
        {
          "title": "Politician",
          "rating": 4,
          "fit": "Very good fit",
          "field": "Public life and politics",
          "why": "Saturn rules your Midheaven and stands in Capricorn in your 10th house."
        },
        {
          "title": "Policy researcher",
          "rating": 4,
          "fit": "Very good fit",
          "field": "Research and investigation",
          "why": "Saturn rules your Midheaven and stands in Capricorn in your 10th house."
        },
        {
          "title": "Chief executive",
          "rating": 4,
          "fit": "Very good fit",
          "field": "Leading and founding",
          "why": "Saturn rules your Midheaven and stands in Capricorn in your 10th house."
        },
        {
          "title": "Civil servant",
          "rating": 4,
          "fit": "Very good fit",
          "field": "Public life and politics",
          "why": "Saturn rules your Midheaven and stands in Capricorn in your 10th house."
        },
        {
          "title": "Research scientist",
          "rating": 3,
          "fit": "Good fit",
          "field": "Research and investigation",
          "why": "Saturn rules your Midheaven and stands in Capricorn in your 10th house."
        },
        {
          "title": "Intelligence analyst",
          "rating": 3,
          "fit": "Good fit",
          "field": "Research and investigation",
          "why": "Saturn rules your Midheaven and stands in Capricorn in your 10th house."
        },
        {
          "title": "Founder",
          "rating": 3,
          "fit": "Good fit",
          "field": "Leading and founding",
          "why": "Saturn rules your Midheaven and stands in Capricorn in your 10th house."
        },
        {
          "title": "Film director",
          "rating": 3,
          "fit": "Good fit",
          "field": "Performing and entertainment",
          "why": "Mercury and Venus rule your action, by Ptolemy's rule: the arts of the Muses, music, poetry, theatre and painting."
        },
        {
          "title": "Designer",
          "rating": 3,
          "fit": "Good fit",
          "field": "Art and design",
          "why": "Venus in Capricorn, in your 10th house of career."
        },
        {
          "title": "Management consultant",
          "rating": 3,
          "fit": "Good fit",
          "field": "Leading and founding",
          "why": "Saturn rules your Midheaven and stands in Capricorn in your 10th house."
        },
        {
          "title": "Economist",
          "rating": 3,
          "fit": "Good fit",
          "field": "Finance and investing",
          "why": "Saturn testifies to your ruler of action, by Ptolemy's rule: care of what belongs to others, and of the sacred."
        },
        {
          "title": "Musician",
          "rating": 3,
          "fit": "Good fit",
          "field": "Performing and entertainment",
          "why": "Mercury and Venus rule your action, by Ptolemy's rule: the arts of the Muses, music, poetry, theatre and painting."
        }
      ]
    },
    "vedic": {
      "lead": "Your chart points most to sales and commerce, then to teaching and law and to technology and engineering.",
      "style": "Your 10th house in Sagittarius: you do best with freedom, travel and big ideas.",
      "paths": [
        {
          "id": "trade",
          "title": "Sales and commerce",
          "fit": "Good fit",
          "roles": [
            "Salesperson",
            "Merchant",
            "Buyer",
            "Travel agent"
          ],
          "text": "You connect people with what they need, and you enjoy the deal. Sales, commerce and travel suit you.",
          "reasons": [
            "Mercury in Sagittarius, in your 10th house.",
            "Your 10th house of career in Sagittarius.",
            "Venus in Sagittarius, in your 10th house.",
            "Rahu in Pisces, in the 10th house from your Moon."
          ]
        },
        {
          "id": "teach",
          "title": "Teaching and law",
          "fit": "Good fit",
          "roles": [
            "Teacher",
            "Lawyer",
            "Professor",
            "Judge"
          ],
          "text": "You like to explain, to judge fairly and to pass on what you know. Teaching, law and higher learning suit you.",
          "reasons": [
            "Your 10th house of career in Sagittarius.",
            "Jupiter rules your 10th house and stands in Leo in your 6th house.",
            "Jupiter is your Amatyakaraka, Jaimini's planet of career.",
            "Jupiter in Leo aspects your 10th house."
          ]
        },
        {
          "id": "tech",
          "title": "Technology and engineering",
          "fit": "Good fit",
          "roles": [
            "Software engineer",
            "Engineer",
            "Inventor",
            "Product builder"
          ],
          "text": "You think in systems and like to build what did not exist yet. Technology, engineering and invention suit you.",
          "reasons": [
            "Saturn in Sagittarius, in your 10th house.",
            "Rahu in Pisces, in the 10th house from your Moon.",
            "Mercury in Sagittarius, in your 10th house.",
            "Mars in Pisces, in the 10th house from your Moon."
          ]
        }
      ],
      "close": [],
      "careers": [
        {
          "title": "Salesperson",
          "rating": 3,
          "fit": "Good fit",
          "field": "Sales and commerce",
          "why": "Mercury in Sagittarius, in your 10th house."
        },
        {
          "title": "Teacher",
          "rating": 3,
          "fit": "Good fit",
          "field": "Teaching and law",
          "why": "Your 10th house of career in Sagittarius."
        },
        {
          "title": "Merchant",
          "rating": 3,
          "fit": "Good fit",
          "field": "Sales and commerce",
          "why": "Mercury in Sagittarius, in your 10th house."
        },
        {
          "title": "Travel agent",
          "rating": 3,
          "fit": "Good fit",
          "field": "Sales and commerce",
          "why": "Mercury in Sagittarius, in your 10th house."
        },
        {
          "title": "Lawyer",
          "rating": 3,
          "fit": "Good fit",
          "field": "Teaching and law",
          "why": "Your 10th house of career in Sagittarius."
        },
        {
          "title": "Translator",
          "rating": 3,
          "fit": "Good fit",
          "field": "Writing and media",
          "why": "Mercury in Sagittarius, in your 10th house."
        },
        {
          "title": "Judge",
          "rating": 3,
          "fit": "Good fit",
          "field": "Teaching and law",
          "why": "Your 10th house of career in Sagittarius."
        },
        {
          "title": "Marketer",
          "rating": 3,
          "fit": "Good fit",
          "field": "Writing and media",
          "why": "Mercury in Sagittarius, in your 10th house."
        },
        {
          "title": "Editor",
          "rating": 3,
          "fit": "Good fit",
          "field": "Writing and media",
          "why": "Mercury in Sagittarius, in your 10th house."
        },
        {
          "title": "Minister",
          "rating": 3,
          "fit": "Good fit",
          "field": "Spirit and healing arts",
          "why": "Jupiter rules your 10th house and stands in Leo in your 6th house."
        },
        {
          "title": "Inventor",
          "rating": 3,
          "fit": "Good fit",
          "field": "Technology and engineering",
          "why": "Rahu in Pisces, in the 10th house from your Moon."
        },
        {
          "title": "Diplomat",
          "rating": 3,
          "fit": "Good fit",
          "field": "Public life and politics",
          "why": "Saturn in Sagittarius, in your 10th house."
        }
      ]
    }
  },
  "love": {
    "western": {
      "score": 57,
      "verdict": {
        "id": "patient",
        "title": "Lasting love, in its own time",
        "text": "A stable relationship is in your chart, though it asks for patience or some work. What helps and what gets in the way are below."
      },
      "helps": [
        {
          "id": "venus-strong",
          "title": "Venus strong in your chart",
          "power": "Very strong",
          "detail": "Venus in Capricorn, strong by sign, house and condition.",
          "text": "Venus, the planet of love, is strong by sign, house and condition. Astrologers read love from Venus first, after the 7th house."
        },
        {
          "id": "seventh-ruler-strong",
          "title": "Your partner's planet is strong",
          "power": "Strong",
          "detail": "Venus in Capricorn, the ruler of your 7th house, in your 10th house.",
          "text": "The ruler of your 7th house, the house of marriage, is strong by sign or by house. Traditional astrology reads the partner and the marriage from this planet."
        },
        {
          "id": "venus-jupiter",
          "title": "Venus with Jupiter",
          "power": "Strong",
          "detail": "Venus in Capricorn trine Jupiter in Virgo, 0.0° from exact.",
          "text": "The two planets of good fortune meet. Generosity, goodwill and pleasure in love."
        },
        {
          "id": "saturn-strong",
          "title": "A lot of Saturn",
          "power": "Moderate",
          "detail": "Saturn in Capricorn, in your 10th house.",
          "text": "Saturn is prominent in your chart. Astrologers say people with a lot of Saturn are the most likely to marry or keep a long partnership."
        },
        {
          "id": "rulers-joined",
          "title": "You and your partner, joined",
          "power": "Light",
          "detail": "Mars rules your chart and Venus your 7th house. Mars in Pisces sextile Venus in Capricorn, 5.0° from exact.",
          "text": "The ruler of your chart and the ruler of your 7th house are linked. The self and the partner pull together."
        },
        {
          "id": "venus-mars",
          "title": "Warmth and attraction",
          "power": "Light",
          "detail": "Venus in Capricorn sextile Mars in Pisces, 5.0° from exact.",
          "text": "Venus in sextile or trine with Mars: attraction turns easily into affection."
        }
      ],
      "hinders": [
        {
          "id": "uranus-seventh",
          "title": "Uranus in your house of marriage",
          "power": "Strong",
          "detail": "Uranus in Libra, in your 7th house.",
          "text": "Uranus in the 7th house: you need freedom inside any couple, and astrologers say people with it often enjoy being unattached."
        },
        {
          "id": "venus-uranus",
          "title": "Venus with Uranus",
          "power": "Strong",
          "detail": "Venus in Capricorn square Uranus in Libra, 0.0° from exact.",
          "text": "Venus with Uranus by conjunction, square or opposition: love that starts suddenly and wants space. Exciting, and hard to settle."
        },
        {
          "id": "moon-saturn",
          "title": "The Moon with Saturn",
          "power": "Strong",
          "detail": "Moon in Cancer opposite Saturn in Capricorn, 0.0° from exact.",
          "text": "Feelings held back. You may hide what you need, and love takes time to feel safe."
        },
        {
          "id": "free-signs",
          "title": "Signs of freedom",
          "power": "Light",
          "detail": "The Sun in Aquarius.",
          "text": "Sagittarius and Aquarius, the signs that value freedom most, are strong in your chart."
        }
      ],
      "alone": {
        "content": [
          {
            "id": "uranus-seventh",
            "title": "Uranus in your house of marriage",
            "power": "Strong",
            "detail": "Uranus in Libra, in your 7th house.",
            "text": "Freedom matters more to you than belonging. Astrologers say people with Uranus here often enjoy being single."
          },
          {
            "id": "sun-uranus-trine",
            "title": "Your own path",
            "power": "Strong",
            "detail": "Sun in Aquarius trine Uranus in Libra, 0.0° from exact.",
            "text": "The Sun in trine with Uranus: confidence in being different, and in choosing your own life whatever others expect."
          },
          {
            "id": "vocation",
            "title": "Work as a calling",
            "power": "Strong",
            "detail": "Mercury, Venus and Saturn in your 10th house.",
            "text": "Your Sun, Saturn or several planets in the 10th house: your work can be the great love of your life."
          },
          {
            "id": "free-signs",
            "title": "Signs of freedom",
            "power": "Light",
            "detail": "The Sun in Aquarius.",
            "text": "Sagittarius and Aquarius are at ease alone, and they grow through freedom, travel and friends."
          }
        ],
        "lonely": [
          {
            "id": "venus-uranus-torn",
            "title": "Torn between closeness and freedom",
            "power": "Strong",
            "detail": "Venus in Capricorn square Uranus in Libra, 0.0° from exact.",
            "text": "Venus in square or opposition with Uranus: you want connection, then feel hemmed in, and miss people most when apart."
          },
          {
            "id": "moon-saturn",
            "title": "The Moon with Saturn",
            "power": "Strong",
            "detail": "Moon in Cancer opposite Saturn in Capricorn, 0.0° from exact.",
            "text": "Feelings held in. Astrologers read the Moon with Saturn as a tendency to feel alone, even among people."
          }
        ]
      }
    },
    "vedic": {
      "score": 72,
      "verdict": {
        "id": "partner",
        "title": "Made for lasting love",
        "text": "Your chart leans clearly toward a stable relationship or marriage. The signs of commitment outweigh the signs of freedom."
      },
      "helps": [
        {
          "id": "seventh-lord-strong",
          "title": "A strong lord of marriage",
          "power": "Strong",
          "detail": "Mercury in Sagittarius, in your 10th house, lord of your 7th house.",
          "text": "The lord of your 7th house is strong by sign or by house. The classics read marriage from this planet first."
        },
        {
          "id": "jupiter-protects",
          "title": "Jupiter protects your marriage",
          "power": "Strong",
          "detail": "Jupiter in Leo aspects Mercury, lord of your 7th house.",
          "text": "Jupiter is in your 7th house or casts its aspect on it or on its lord. The classics hold that Jupiter's aspect guards a marriage."
        },
        {
          "id": "venus-seventh-good",
          "title": "A benefic opposite your Venus",
          "power": "Very strong",
          "detail": "Moon in Gemini in the 7th house from your Venus.",
          "text": "A benefic in the 7th house from Venus, the second place the classics read the spouse from."
        },
        {
          "id": "love-marriage",
          "title": "Romance that turns into marriage",
          "power": "Strong",
          "detail": "The lords of your 5th and 7th houses: The Moon in Gemini and Mercury in Sagittarius aspect each other.",
          "text": "The lords of your 5th house of romance and your 7th house of marriage are joined. The classics read it as a love marriage."
        },
        {
          "id": "venus-placed",
          "title": "Venus well placed",
          "power": "Strong",
          "detail": "Venus in Sagittarius, in your 10th house.",
          "text": "Venus in a kendra or a trikona of your chart: love has room to grow."
        },
        {
          "id": "lagna-seventh",
          "title": "You and your partner, joined",
          "power": "Light",
          "detail": "The lords of your 1st and 7th houses: Jupiter in Leo aspects Mercury in Sagittarius.",
          "text": "The lord of your lagna and the lord of your 7th house are joined: you and your partner pull together."
        }
      ],
      "hinders": [
        {
          "id": "node-seventh",
          "title": "Rahu or Ketu in your house of marriage",
          "power": "Strong",
          "detail": "Ketu in Virgo, in your 7th house.",
          "text": "A node in your 7th house: an unusual partner or a detached heart. Marriage does not follow the usual path."
        },
        {
          "id": "saturn-seventh",
          "title": "Saturn on your house of marriage",
          "power": "Strong",
          "detail": "Saturn in Sagittarius aspects your 7th house.",
          "text": "Saturn in your 7th house or aspecting it: marriage comes later, often to someone older or more serious."
        }
      ],
      "alone": {
        "content": [
          {
            "id": "moon-lord-saturn",
            "title": "Saturn on the lord of your Moon",
            "power": "Strong",
            "detail": "Saturn on Mercury, lord of your Moon's sign.",
            "text": "The classics give Saturn on the lord of the Moon's sign as a sign of renunciation: content with little and with yourself."
          },
          {
            "id": "ketu-seventh",
            "title": "Ketu in your house of marriage",
            "power": "Strong",
            "detail": "Ketu in Virgo, in your 7th house.",
            "text": "Ketu in the 7th house: detached from partnership, and at peace with it."
          }
        ],
        "lonely": []
      }
    }
  },
  "caveat": "For reflection and fun, not a forecast."
};
